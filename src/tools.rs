//! What the three tools do, as plain async functions over a `Seerr`, the counters and the caller's
//! identity. The rmcp layer (`server.rs`) only extracts the identity and the elicitation; the
//! confirmation is passed in as `ask`, so every path that must file nothing is testable without a client.
//!
//! `Ok` is text for the model; `Err` is text too, returned as a tool error. Both carry what came of
//! the call, which `http.rs` counts.

use std::future::Future;

use rmcp::schemars;
use serde::Deserialize;

use crate::call::Told;
use crate::config::{Identity, Language};
use crate::metrics::{
    Metrics, LANGUAGE_SKIPPED, REQUEST_FAILURES, REQUEST_SKIPPED, SEERR_FAILURES,
};
use crate::seerr::{Details, MediaInfo, MediaType, Seerr, SeerrError};

/// TMDB titles and Seerr display names are untrusted input to the model.
const MAX_TITLE: usize = 120;
const MAX_NAME: usize = 64;
const SEARCH_RESULTS: usize = 3;
/// Seerr pages (20 hits each) one search may read, whatever `skip` asks for.
const SEARCH_PAGES: u32 = 5;
// The newest ones are what a retry needs, and each row costs a Seerr lookup and tokens on every later call.
const MY_REQUESTS: usize = 5;

/// What a declined confirmation answers, in the person's language.
#[must_use]
pub fn not_requested(lang: Language) -> &'static str {
    lang.text("not_requested")
}

/// What an unanswered confirmation answers: the person did not say no.
#[must_use]
pub fn no_answer(lang: Language) -> &'static str {
    lang.text("no_answer")
}

/// The user's answer to the confirmation. `Dismissed` is a form closed without a choice, which is also
/// how a chat client reports its own timeout: a user outcome. `NoAnswer` is a client that never
/// answered at all, or a broken exchange: a fault.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Accepted,
    Declined,
    Dismissed,
    NoAnswer,
}

#[derive(Debug, Clone, Copy, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum All {
    All,
}

#[derive(Debug, Clone, Deserialize, schemars::JsonSchema)]
#[serde(untagged)]
pub enum Seasons {
    /// Every season not yet available or requested.
    All(All),
    /// Season numbers, as `search_media` lists them.
    List(Vec<u32>),
}

#[derive(Debug, Clone, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RequestArgs {
    /// The TMDB id `search_media` gave.
    pub tmdb_id: u32,
    /// `movie` or `tv`, as `search_media` gave.
    #[serde(rename = "type")]
    pub media_type: MediaType,
    /// For a series: a list of season numbers, or "all". Ignored for a film.
    #[serde(default)]
    pub seasons: Option<Seasons>,
    /// The ISO 639-1 code of the language the person wrote in, such as "en". The confirmation uses it.
    #[serde(default)]
    pub language: Option<String>,
}

/// The caller as they wrote this message: in the language the model names when this build has a
/// locale for it, else in the profile's. No code is the model's own fallback and is not counted; a
/// code this build lacks is, because the person then reads a language they did not write in.
fn writing_in(who: &Identity, code: Option<&str>, metrics: &Metrics) -> Identity {
    let mut who = who.clone();
    // Blank is the model leaving the argument empty, not naming a language: treated as absent.
    let Some(code) = code.map(str::trim).filter(|c| !c.is_empty()) else {
        return who;
    };
    // A region or script ("en-US", "fr_FR") does not change which locale fits.
    let primary = code.split(['-', '_']).next().unwrap_or(code);
    match Language::parse(&primary.to_ascii_lowercase()) {
        Some(lang) => who.language = lang,
        None => {
            metrics.inc(LANGUAGE_SKIPPED, "unsupported_language");
            tracing::info!(profile = %who.profile, code = %clean(code, 16), "no locale for the named language, using the profile's");
        }
    }
    who
}

fn clean(s: &str, max: usize) -> String {
    s.chars().filter(|c| !c.is_control()).take(max).collect()
}

fn day(iso: &str) -> String {
    clean(iso, 10)
}

fn title_year(d: &Details) -> String {
    let title = clean(&d.title, MAX_TITLE);
    match &d.year {
        Some(y) => format!("« {title} » ({})", clean(y, 4)),
        None => format!("« {title} »"),
    }
}

/// A search hit's titles: the person's language first, then the other one, then the original when it
/// is neither. TMDB matches a query against every title but shows one, so without the others a person
/// asking by the other language's title could not recognise the hit.
fn titles_year(mine: &Details, other: &Details) -> String {
    let title = clean(&mine.title, MAX_TITLE);
    let other_title = clean(&other.title, MAX_TITLE);
    let original = clean(&mine.original_title, MAX_TITLE);
    let mut out = format!("« {title} »");
    if !other_title.is_empty() && other_title != title {
        out.push_str(&format!(" / « {other_title} »"));
    }
    let mut notes = Vec::new();
    if !original.is_empty() && original != title && original != other_title {
        notes.push(format!("original « {original} »"));
    }
    if let Some(y) = &mine.year {
        notes.push(clean(y, 4));
    }
    if !notes.is_empty() {
        out.push_str(&format!(" ({})", notes.join(", ")));
    }
    out
}

fn list(seasons: &[u32]) -> String {
    seasons
        .iter()
        .map(u32::to_string)
        .collect::<Vec<_>>()
        .join(", ")
}

/// "3", "2 and 3" or "1, 2 and 3", for a sentence the person reads.
fn list_in_words(lang: Language, seasons: &[u32]) -> String {
    match seasons {
        [first @ .., last] if !first.is_empty() => {
            format!("{}{}{last}", list(first), lang.text("and"))
        }
        _ => list(seasons),
    }
}

/// ", season 3" / ", seasons 2, 3", for the model's English text.
fn seasons_phrase(seasons: &[u32], one: &str, many: &str) -> String {
    match seasons {
        [] => String::new(),
        [n] => format!(", {one} {n}"),
        _ => format!(", {many} {}", list(seasons)),
    }
}

/// "requested by X on YYYY-MM-DD", from the newest request Seerr holds.
fn requested_by(media: &MediaInfo) -> String {
    media
        .requests
        .iter()
        .max_by(|a, b| a.created_at.cmp(&b.created_at))
        .map_or_else(
            || "requested".to_string(),
            |r| {
                format!(
                    "requested by {} on {}",
                    clean(&r.requested_by, MAX_NAME),
                    day(&r.created_at)
                )
            },
        )
}

/// Counts a fault and words it for the model. An answer variant out of place (a 409 on a GET, say)
/// is a response this client does not understand, so it counts as `unexpected`.
fn fault(metrics: &Metrics, e: &SeerrError) -> Told {
    let kind = match e {
        SeerrError::Unreachable => "unreachable",
        SeerrError::Http5xx(_) => "http_5xx",
        SeerrError::PermissionDenied => "permission_denied",
        _ => "unexpected",
    };
    metrics.inc(SEERR_FAILURES, kind);
    tracing::warn!(?e, "seerr call failed");
    let text = match e {
        SeerrError::PermissionDenied => {
            "Seerr refused: this account may not request this. Nothing was requested.".to_string()
        }
        _ => format!("Seerr is not answering properly right now ({kind}). Try again later."),
    };
    Told::new("failed", text)
}

fn availability(media: Option<&MediaInfo>) -> String {
    match media.map(|m| m.status) {
        Some(5) => "available".to_string(),
        Some(4) => "partly available".to_string(),
        Some(2 | 3) => requested_by(media.expect("matched Some")),
        Some(6) => "blocklisted, cannot be requested".to_string(),
        _ => "not requested yet".to_string(),
    }
}

/// The query without a trailing year, "Title 2024" or "Title (2024)"; None when it has none, or is
/// nothing but one ("1917").
fn without_year(query: &str) -> Option<&str> {
    let q = query.trim_end();
    let (head, digits) = match q.strip_suffix(')') {
        Some(inner) => inner.rsplit_once('(')?,
        None => q.rsplit_once(' ')?,
    };
    let head = head.trim_end();
    let is_year = digits.len() == 4 && digits.bytes().all(|b| b.is_ascii_digit());
    (is_year && !head.is_empty()).then_some(head)
}

/// The matches read so far, and whether Seerr has pages that were not read.
struct Matches {
    hits: Vec<(MediaType, u32)>,
    unread: bool,
}

/// Reads Seerr's pages until one match more than `shown` is known, which is what tells a full answer
/// from a cut one. Seerr's own total counts people and collections, so it cannot tell. A fault on a
/// later page is counted, and keeps the matches already read.
async fn matches(
    seerr: &Seerr,
    metrics: &Metrics,
    who: &Identity,
    query: &str,
    shown: usize,
) -> Result<Matches, Told> {
    let mut found = Matches {
        hits: Vec::new(),
        unread: true,
    };
    for page in 1..=SEARCH_PAGES {
        let read = seerr
            .search(who.seerr_user_id, query, who.language.code(), page)
            .await
            .map_err(|e| fault(metrics, &e));
        let (hits, more) = match read {
            Ok(read) => read,
            Err(_) if !found.hits.is_empty() => break,
            Err(told) => return Err(told),
        };
        found.hits.extend(hits);
        found.unread = more;
        if !more || found.hits.len() > shown {
            break;
        }
    }
    Ok(found)
}

/// What follows the list when it is not all of the matches, for the model: without it, the model
/// presents the ones it got as the only ones. Empty when nothing is left.
fn what_is_left(found: &Matches, skip: usize, shown: usize) -> String {
    let total = found.hits.len();
    let at_least = if found.unread { "at least " } else { "" };
    if total > shown {
        return format!(
            "\n\nFor you, not to repeat: these are matches {} to {shown} of {at_least}{total}. Say that \
             there are more; skip {shown} gives the next ones.",
            skip + 1
        );
    }
    if found.unread {
        return "\n\nFor you, not to repeat: there may be more matches than could be read. Say so, \
                and search again with more words of the title."
            .to_string();
    }
    String::new()
}

/// `skip`: how many matches the person has already seen.
///
/// # Errors
/// A Seerr fault, counted, as text.
pub async fn search_media(
    seerr: &Seerr,
    metrics: &Metrics,
    who: &Identity,
    query: &str,
    skip: u32,
) -> Result<Told, Told> {
    let (user, lang) = (who.seerr_user_id, who.language);
    // In a one-language household the second call repeats the first, and its title is dropped as a
    // duplicate.
    let other = who.second_language.unwrap_or(lang);
    let skip = skip as usize;
    let last = skip.saturating_add(SEARCH_RESULTS);
    let mut found = matches(seerr, metrics, who, query, last).await?;
    // Seerr finds nothing once a year follows the title, even the right one ("Soldat Collins 2024"),
    // so a miss is retried once without it. Pages left unread are no miss.
    let miss = found.hits.is_empty() && !found.unread;
    if let (true, Some(bare)) = (miss, without_year(query)) {
        found = matches(seerr, metrics, who, bare, last).await?;
    }
    if found.hits.is_empty() && found.unread {
        let text = format!(
            "The first results for {:?} are all people or collections, not films or series. Search \
             again with more words of the title.",
            clean(query, MAX_TITLE)
        );
        return Ok(Told::new("not_found", text));
    }
    if found.hits.is_empty() {
        // Search matches every translation, so a different title or a single word is the next try.
        // seerr-mcp cannot count a model's retries, so the stop is in the text: without it, models
        // searched 8 to 21 times while the person waited. The same text answers the retry's own miss,
        // so it says which case it is, per title since one chat asks for several: an unconditional
        // "try one more" chained retries (2 to 7).
        let text = format!(
            "Nothing found for {:?}. The search matches whole words of a title in any language. If \
             this was your first search for it, check the exact title with a web search if you have one, and \
             try one more, with the English or original title or one distinctive word of it. If it was \
             already your second, stop searching: tell the person nothing matched, offer up to 3 \
             similar titles you know of, and ask what else they remember of it.",
            clean(query, MAX_TITLE)
        );
        return Ok(Told::new("not_found", text));
    }
    let total = found.hits.len();
    if skip >= total {
        let text = format!(
            "No match after the first {total}.{}",
            what_is_left(&found, skip, total)
        );
        return Ok(Told::new("no_more", text));
    }
    let left = what_is_left(&found, skip, last.min(total));
    // Each hit's details in both languages, every call at once: six round trips cost one.
    let both = |hit: Option<(MediaType, u32)>| async move {
        let (media_type, id) = hit?;
        let (mine, theirs) = tokio::join!(
            seerr.details(user, media_type, id, lang.code()),
            seerr.details(user, media_type, id, other.code()),
        );
        Some((media_type, id, mine.and_then(|m| theirs.map(|t| (m, t)))))
    };
    // tokio::join! has a fixed arity, so a change to SEARCH_RESULTS must change this call too.
    const _: () = assert!(SEARCH_RESULTS == 3);
    let mut top = found.hits.into_iter().skip(skip).take(SEARCH_RESULTS);
    let (a, b, c) = tokio::join!(both(top.next()), both(top.next()), both(top.next()));
    let mut lines = Vec::new();
    for (media_type, id, found) in [a, b, c].into_iter().flatten() {
        let (d, other_d) = found.map_err(|e| fault(metrics, &e))?;
        let label = match media_type {
            MediaType::Movie => format!("film {}, tmdb {id}", titles_year(&d, &other_d)),
            MediaType::Tv => format!(
                "series {}, tmdb {id}, seasons {}",
                titles_year(&d, &other_d),
                list(&d.seasons)
            ),
        };
        lines.push(format!("- {label}: {}", availability(d.media.as_ref())));
    }
    let outcome = if left.is_empty() {
        "found"
    } else {
        "found_more"
    };
    Ok(Told::new(outcome, lines.join("\n") + &left))
}

/// Which of `wanted` seasons Seerr already covers (pending, processing, partly or fully available).
fn covered(media: Option<&MediaInfo>, season: u32) -> Option<u8> {
    let media = media?;
    if media.status == 5 {
        return Some(5);
    }
    media
        .seasons
        .iter()
        .find(|(n, status)| *n == season && (2..=5).contains(status))
        .map(|(_, status)| *status)
}

fn confirmation(d: &Details, media_type: MediaType, seasons: &[u32], lang: Language) -> String {
    let title = clean(&d.title, MAX_TITLE);
    let year = d.year.as_deref().map(|y| clean(y, 4));
    let with_year = lang.fragment("with_year", "year", year.as_deref());
    // No ✅/❌ legend: Hermes prints its own, in the person's language.
    let key = match media_type {
        MediaType::Movie => "confirm_movie".to_string(),
        MediaType::Tv => lang.plural("confirm_tv", seasons.len()),
    };
    lang.render(
        &key,
        &[
            ("title", &title),
            ("with_year", &with_year),
            ("seasons", &list_in_words(lang, seasons)),
        ],
    )
}

/// The seasons to file, or why nothing will be asked. `Ok(Err(told))` is an answer for the user
/// (already covered); `Err(told)` is a bad argument.
fn seasons_to_file(
    d: &Details,
    wanted: Option<&Seasons>,
    metrics: &Metrics,
) -> Result<Result<Vec<u32>, Told>, Told> {
    let bad = |text| Told::new("bad_seasons", text);
    let wanted = match wanted {
        None => {
            return Err(bad(format!(
                "Say which seasons of {} to request: {}, or \"all\".",
                title_year(d),
                list(&d.seasons)
            )))
        }
        Some(Seasons::All(_)) => d.seasons.clone(),
        Some(Seasons::List(list_)) => {
            if let Some(n) = list_.iter().find(|n| !d.seasons.contains(n)) {
                return Err(bad(format!(
                    "{} has no season {n}; its seasons are {}.",
                    title_year(d),
                    list(&d.seasons)
                )));
            }
            list_.clone()
        }
    };
    if wanted.is_empty() {
        return Err(bad(format!(
            "Say which seasons of {} to request.",
            title_year(d)
        )));
    }
    let open: Vec<u32> = wanted
        .iter()
        .copied()
        .filter(|n| covered(d.media.as_ref(), *n).is_none())
        .collect();
    if !open.is_empty() {
        return Ok(Ok(open));
    }
    let all_available = wanted
        .iter()
        .all(|n| matches!(covered(d.media.as_ref(), *n), Some(4 | 5)));
    Ok(Err(already(d, all_available, metrics)))
}

fn already(d: &Details, available: bool, metrics: &Metrics) -> Told {
    if available {
        metrics.inc(REQUEST_SKIPPED, "already_available");
        let text = format!("{} is already available on Jellyfin.", title_year(d));
        return Told::new("already_available", text);
    }
    metrics.inc(REQUEST_SKIPPED, "duplicate");
    let by = d
        .media
        .as_ref()
        .map_or_else(|| "requested".to_string(), requested_by);
    Told::new("duplicate", format!("{} was already {by}.", title_year(d)))
}

/// `can_ask`: the client declared form elicitation. `ask` shows the confirmation and returns the
/// answer. `cancelled` is read after an accept, so a late tap cannot file a request the user was
/// already told had failed.
///
/// # Errors
/// A bad argument, or a Seerr fault (counted), as text.
pub async fn request_media<F, Fut>(
    seerr: &Seerr,
    metrics: &Metrics,
    who: &Identity,
    args: RequestArgs,
    can_ask: bool,
    ask: F,
    cancelled: impl Fn() -> bool,
) -> Result<Told, Told>
where
    F: FnOnce(String) -> Fut,
    Fut: Future<Output = Answer>,
{
    // Every later read of `who.language` follows, the TMDB title included.
    let who = &writing_in(who, args.language.as_deref(), metrics);
    if !can_ask {
        metrics.inc(REQUEST_FAILURES, "elicitation_unsupported");
        return Ok(Told::new(
            "cannot_ask",
            "This chat cannot ask for a confirmation, so nothing was requested. \
             Use Seerr's web page instead.",
        ));
    }
    let user = who.seerr_user_id;
    let lang = who.language.code();
    let d = seerr
        .details(user, args.media_type, args.tmdb_id, lang)
        .await
        .map_err(|e| fault(metrics, &e))?;

    let seasons = match args.media_type {
        MediaType::Movie => match d.media.as_ref().map(|m| m.status) {
            Some(5) => return Ok(already(&d, true, metrics)),
            Some(2..=4) => return Ok(already(&d, false, metrics)),
            Some(6) => {
                let text = format!(
                    "{} is blocklisted in Seerr and cannot be requested.",
                    title_year(&d)
                );
                return Ok(Told::new("blocklisted", text));
            }
            _ => Vec::new(),
        },
        MediaType::Tv => match seasons_to_file(&d, args.seasons.as_ref(), metrics)? {
            Ok(open) => open,
            Err(answer) => return Ok(answer),
        },
    };

    match ask(confirmation(&d, args.media_type, &seasons, who.language)).await {
        Answer::Accepted if !cancelled() => {}
        Answer::Declined => {
            metrics.inc(REQUEST_SKIPPED, "declined");
            return Ok(Told::new("declined", not_requested(who.language)));
        }
        Answer::Dismissed => {
            metrics.inc(REQUEST_SKIPPED, "unanswered");
            return Ok(Told::new("unanswered", no_answer(who.language)));
        }
        // No answer in time, or an accept that arrived after the call was abandoned.
        Answer::Accepted | Answer::NoAnswer => {
            metrics.inc(REQUEST_FAILURES, "timeout");
            return Ok(Told::new("unanswered", no_answer(who.language)));
        }
    }

    let filed = seerr
        .request(user, args.media_type, args.tmdb_id, Some(&seasons))
        .await;
    match filed {
        Ok(()) => Ok(Told::new(
            "requested",
            format!(
                "Requested {}{}.",
                title_year(&d),
                seasons_phrase(&seasons, "season", "seasons")
            ),
        )),
        Err(SeerrError::Duplicate) => {
            // Someone filed between the re-read and the POST: read back who.
            let again = seerr
                .details(user, args.media_type, args.tmdb_id, lang)
                .await
                .unwrap_or(d);
            Ok(already(&again, false, metrics))
        }
        Err(SeerrError::NothingToRequest) => Ok(already(&d, true, metrics)),
        Err(SeerrError::Quota) => {
            metrics.inc(REQUEST_SKIPPED, "quota");
            Ok(Told::new(
                "quota",
                "Not requested: your Seerr quota is used up for now.",
            ))
        }
        Err(e) => Err(fault(metrics, &e)),
    }
}

/// # Errors
/// A Seerr fault, counted, as text.
pub async fn my_requests(seerr: &Seerr, metrics: &Metrics, who: &Identity) -> Result<Told, Told> {
    let user = who.seerr_user_id;
    // One more than is shown, which is what tells a full list from a cut one.
    let mut rows = seerr
        .user_requests(user, MY_REQUESTS as u32 + 1)
        .await
        .map_err(|e| fault(metrics, &e))?;
    let older = rows.len() > MY_REQUESTS;
    rows.truncate(MY_REQUESTS);
    if rows.is_empty() {
        return Ok(Told::new("none", "No requests yet."));
    }
    let mut lines = Vec::new();
    for r in rows {
        let d = seerr
            .details(user, r.media_type, r.tmdb_id, who.language.code())
            .await
            .map_err(|e| fault(metrics, &e))?;
        // Three statuses, plus "declined": calling a refused request "requested"
        // would have the user waiting for something that will never come.
        let status = match (r.request_status, r.media_status) {
            (3, _) => "declined",
            (_, 5) => "ready on Jellyfin",
            (_, 3 | 4) => "downloading",
            _ => "requested",
        };
        lines.push(format!(
            "- {}, {}: {status}{}",
            title_year(&d),
            day(&r.created_at),
            match r.seasons.as_slice() {
                [] => String::new(),
                s => format!(
                    " ({})",
                    seasons_phrase(s, "season", "seasons").trim_start_matches(", ")
                ),
            }
        ));
    }
    let mut text = lines.join("\n");
    if !older {
        return Ok(Told::new("listed", text));
    }
    // Without it, the model tells the person they never asked for a title that is only older (HER-134).
    // "Now", since Seerr says "not requested yet" of a title whose old request was declined.
    text += &format!(
        "\n\nFor you, not to repeat: these are only the {MY_REQUESTS} latest requests. They made \
         older ones, left out here: tell them so, and never that a title missing here was not \
         requested. search_media says where it stands now."
    );
    Ok(Told::new("listed_more", text))
}
