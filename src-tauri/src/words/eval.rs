//! Compares local AI models on what Learn English asks of them: practice
//! sentences, word chunks (and judging their wrong options), speaking drills
//! and Write & Polish. It sends Mochi's own prompts, keeps what Mochi's own
//! checks keep, and scores what can be scored.
//!
//! Start a llama-server with the model to try, then:
//!   MOCHI_EVAL_PORT=18181 MOCHI_EVAL_LABEL=name MOCHI_EVAL_OUT=out.json \
//!   MOCHI_DICT_DB=.../dictionary.sqlite cargo test compare_models -- --ignored --nocapture

use std::sync::Mutex;
use std::time::Instant;

use rusqlite::Connection;
use serde_json::{Value, json};

use super::chunks::{self, Chunk};
use super::{expansions, polish, quiz, sentences};
use crate::llm::{JsonAi, Message, json_request};

/// One request to the server: how long, how many tokens, whether it thought.
struct Call {
    secs: f64,
    tokens: u64,
    thinking: usize,
    ok: bool,
}

/// A llama-server on this machine, with thinking switched off.
struct Remote {
    url: String,
    client: reqwest::Client,
    calls: Mutex<Vec<Call>>,
    /// Every reply as sent, for reading what the checks turned down.
    raw: Mutex<Vec<String>>,
}

impl JsonAi for Remote {
    async fn json(&self, messages: &[Message], schema: Value, temperature: f64, max_tokens: u32) -> Result<Value, String> {
        let mut body = json_request(messages, schema, temperature, max_tokens);
        body["chat_template_kwargs"] = json!({ "enable_thinking": false });
        let start = Instant::now();
        let v: Value = self
            .client
            .post(&self.url)
            .json(&body)
            .send()
            .await
            .map_err(|e| e.to_string())?
            .json()
            .await
            .map_err(|e| e.to_string())?;
        let message = &v["choices"][0]["message"];
        self.raw.lock().unwrap().push(message["content"].as_str().unwrap_or("").to_string());
        let reply = serde_json::from_str(message["content"].as_str().unwrap_or("")).map_err(|e| format!("invalid JSON: {e}"));
        self.calls.lock().unwrap().push(Call {
            secs: start.elapsed().as_secs_f64(),
            tokens: v["usage"]["completion_tokens"].as_u64().unwrap_or(0),
            thinking: message["reasoning_content"].as_str().map_or(0, str::len),
            ok: reply.is_ok(),
        });
        reply
    }
}

const WORDS: [&str; 20] = [
    "deadline", "rent", "appointment", "assignment", "deposit", "commute", "schedule", "refund", "recommend", "borrow",
    "attend", "submit", "apply", "lease", "grocery", "delay", "extension", "tuition", "shift", "volunteer",
];

/// A text to check, with its planted mistakes: words that must go, and any
/// of the fixes that must appear. No mistakes means it should come back as is.
struct Case {
    text: &'static str,
    mistakes: &'static [(&'static str, &'static [&'static str])],
}

const CASES: [Case; 12] = [
    Case { text: "My laptop is broken since Monday, so I can't finish the assignment.", mistakes: &[("is broken since", &["has been broken since"])] },
    Case { text: "I want to discuss about the rent with you tomorrow.", mistakes: &[("discuss about", &["discuss the rent"])] },
    Case { text: "Can you send me the slides from the lecture? I didn't took notes.", mistakes: &[("didn't took", &["didn't take", "did not take"])] },
    Case { text: "I am looking forward to meet you at office hours.", mistakes: &[("forward to meet you", &["forward to meeting"])] },
    Case { text: "She suggested me to apply for a co-op job.", mistakes: &[("suggested me to", &["suggested that i apply", "suggested i apply", "suggested applying"])] },
    Case { text: "We have a exam on next Monday.", mistakes: &[("a exam", &["an exam"]), ("on next monday", &["exam next monday"])] },
    Case { text: "Is it possible to extend the deadline? I was sick in last week.", mistakes: &[("in last week", &["sick last week"])] },
    Case { text: "There is many students waiting outside the library.", mistakes: &[("there is many", &["there are many"])] },
    Case { text: "My professor gave us many homeworks this week.", mistakes: &[("homeworks", &["homework"])] },
    Case { text: "I would like to know if the apartment is still available and how much is the deposit.", mistakes: &[("how much is the deposit", &["how much the deposit is"])] },
    Case { text: "Thanks for letting me know. I'll drop off the keys at the front desk tomorrow morning.", mistakes: &[] },
    Case { text: "hey can u grab some milk on the way home lol", mistakes: &[] },
];

fn lower(s: &str) -> String {
    s.to_lowercase().replace('\u{2019}', "'")
}

#[test]
#[ignore]
fn compare_models() {
    let port = std::env::var("MOCHI_EVAL_PORT").expect("MOCHI_EVAL_PORT");
    let label = std::env::var("MOCHI_EVAL_LABEL").unwrap_or_else(|_| "model".into());
    let out = std::env::var("MOCHI_EVAL_OUT").expect("MOCHI_EVAL_OUT");
    let conn = Connection::open(std::env::var("MOCHI_DICT_DB").expect("MOCHI_DICT_DB")).unwrap();
    let ai = Remote {
        url: format!("http://127.0.0.1:{port}/v1/chat/completions"),
        client: reqwest::Client::new(),
        calls: Mutex::new(Vec::new()),
        raw: Mutex::new(Vec::new()),
    };
    let forms: Vec<quiz::Forms> = WORDS.iter().filter_map(|w| quiz::forms(&conn, w)).collect();
    assert_eq!(forms.len(), WORDS.len(), "every word is in the dictionary");
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    let mut report = json!({ "model": label });
    let mut summary: Vec<String> = Vec::new();
    let timed = |ai: &Remote, from: usize| {
        let calls = ai.calls.lock().unwrap();
        let c = &calls[from..];
        (c.iter().map(|c| c.secs).sum::<f64>(), c.iter().map(|c| c.tokens).sum::<u64>(), c.iter().filter(|c| !c.ok).count(), c.iter().map(|c| c.thinking).sum::<usize>())
    };

    rt.block_on(async {
        // Practice sentences: five words a time, two sentences a word.
        let from = ai.calls.lock().unwrap().len();
        let mut kept = Vec::new();
        for batch in forms.chunks(5) {
            kept.extend(sentences::generate(&ai, batch).await);
        }
        let (secs, tokens, bad, think) = timed(&ai, from);
        summary.push(format!("sentences: kept {}/{} in {secs:.0}s ({tokens} tokens, {bad} bad replies, {think} thinking chars)", kept.len(), forms.len() * 2));
        report["sentences"] = json!(kept.iter().map(|(w, s)| json!({ "word": w, "scene": s.scene, "text": s.text, "zh": s.zh })).collect::<Vec<_>>());

        // Word chunks, judged as Mochi judges them.
        let from = ai.calls.lock().unwrap().len();
        let mut kept: Vec<(String, Chunk)> = Vec::new();
        for batch in forms.chunks(5) {
            kept.extend(chunks::generate(&ai, batch, |c| chunks::blanks(&conn, c)).await);
        }
        let (secs, tokens, bad, think) = timed(&ai, from);
        summary.push(format!("chunks: kept {}/{} in {secs:.0}s ({tokens} tokens, {bad} bad replies, {think} thinking chars)", kept.len(), forms.len() * 2));
        report["chunks"] = json!(kept
            .iter()
            .map(|(w, c)| json!({ "word": w, "chunk": c.chunk, "gap": c.gap, "wrong": c.wrong, "sentence": c.sentence, "zh": c.chunk_zh }))
            .collect::<Vec<_>>());

        // The judge on hand-written chunks, where the answers are known: the
        // real word should be natural, the hand-picked wrong ones not.
        let bank: Vec<&Chunk> = chunks::bank().iter().map(|(_, c)| c).take(20).collect();
        let owned: Vec<Chunk> = bank.iter().map(|c| (*c).clone()).collect();
        let blanked = chunks::blanks(&conn, &owned);
        let mut lines = Vec::new();
        let mut expect = Vec::new();
        for (c, b) in bank.iter().zip(&blanked) {
            let Some(b) = b else { continue };
            for (w, natural) in std::iter::once((&c.gap, true)).chain(c.wrong.iter().take(3).map(|w| (w, false))) {
                lines.push(b.replacen("____", &w.to_uppercase(), 1));
                expect.push((natural, format!("{} [{}]", c.chunk, w)));
            }
        }
        let (mut right_ok, mut right_n, mut wrong_ok, mut wrong_n) = (0, 0, 0, 0);
        let mut misses = Vec::new();
        for (lines, expect) in lines.chunks(40).zip(expect.chunks(40)) {
            let numbered: Vec<String> = lines.iter().enumerate().map(|(i, l)| format!("{}. {l}", i + 1)).collect();
            let (messages, schema, max) = chunks::judge_request(&numbered);
            let reply = ai.json(&messages, schema, 0.0, max).await.unwrap_or(Value::Null);
            let mut said = vec![None; expect.len()];
            for a in reply["answers"].as_array().into_iter().flatten() {
                if let (Some(id), Some(n)) = (a["id"].as_u64(), a["natural"].as_bool()) {
                    if (1..=said.len() as u64).contains(&id) && said[id as usize - 1].is_none() {
                        said[id as usize - 1] = Some(n);
                    }
                }
            }
            for ((natural, what), said) in expect.iter().zip(said) {
                if *natural {
                    right_n += 1;
                } else {
                    wrong_n += 1;
                }
                if said == Some(*natural) {
                    if *natural {
                        right_ok += 1;
                    } else {
                        wrong_ok += 1;
                    }
                } else {
                    misses.push(format!("{what}: said {said:?}"));
                }
            }
        }
        summary.push(format!("judge: real answer called natural {right_ok}/{right_n}, wrong option called wrong {wrong_ok}/{wrong_n}"));
        report["judge_misses"] = json!(misses);

        // Speaking drills, five at a time as Mochi asks for them.
        let from = ai.calls.lock().unwrap().len();
        let mut drills = Vec::new();
        for _ in 0..3 {
            drills.extend(expansions::generate(&ai, 5, None).await);
        }
        let (secs, tokens, bad, think) = timed(&ai, from);
        summary.push(format!("drills: kept {}/15 in {secs:.0}s ({tokens} tokens, {bad} bad replies, {think} thinking chars)", drills.len()));
        report["drills_raw"] = json!(ai.raw.lock().unwrap()[from..].to_vec());
        report["drills"] = json!(drills
            .iter()
            .map(|d| json!({ "scene": d.scene, "core": d.core, "detail": d.detail, "middle": d.middle, "connector": d.connector, "hint": d.hint, "full": d.full }))
            .collect::<Vec<_>>());

        // Write & Polish ("Check this") on planted mistakes.
        let from = ai.calls.lock().unwrap().len();
        let (mut caught, mut planted, mut false_alarms) = (0, 0, 0);
        let mut checks = Vec::new();
        for case in &CASES {
            let fb = polish::check_with(&ai, case.text).await;
            let (corrected, rewrite, shown) = match &fb {
                Ok(f) => (f.corrected.clone(), f.rewrite.clone(), f.mistakes.iter().map(|m| format!("{} → {} ({})", m.wrong, m.right, m.why)).collect()),
                Err(e) => (String::new(), format!("ERROR {e}"), Vec::<String>::new()),
            };
            let got = lower(&corrected);
            let mut found = Vec::new();
            for (gone, fixes) in case.mistakes {
                planted += 1;
                let ok = !got.contains(gone) && fixes.iter().any(|f| got.contains(f));
                caught += ok as usize;
                found.push(json!({ "mistake": gone, "caught": ok }));
            }
            if case.mistakes.is_empty() && !shown.is_empty() {
                false_alarms += 1;
            }
            checks.push(json!({ "text": case.text, "corrected": corrected, "mistakes_shown": shown, "rewrite": rewrite, "planted": found }));
        }
        let (secs, tokens, bad, think) = timed(&ai, from);
        summary.push(format!(
            "polish: caught {caught}/{planted} planted mistakes, {false_alarms}/2 clean texts flagged, in {secs:.0}s ({tokens} tokens, {bad} bad replies, {think} thinking chars)"
        ));
        report["polish"] = json!(checks);
    });

    let calls = ai.calls.lock().unwrap();
    let secs: f64 = calls.iter().map(|c| c.secs).sum();
    let tokens: u64 = calls.iter().map(|c| c.tokens).sum();
    summary.push(format!("all: {} requests, {secs:.0}s, {:.1} tokens/s", calls.len(), tokens as f64 / secs.max(0.001)));
    report["summary"] = json!(summary);
    std::fs::write(&out, serde_json::to_string_pretty(&report).unwrap()).unwrap();
    println!("== {label}\n{}", summary.join("\n"));
}
