//! Build a fresh #65 store from local JSON lines, without fetching or ranking.
use indexall::{Page, Passage, Settings, Writer};
use serde_json::Value;
use std::{io, path::Path};

fn synthetic(row: &Value) -> Page {
    use sha2::{Digest, Sha256};
    let mut body = String::new();
    let passages = row["passages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|line| {
            if !body.is_empty() {
                body.push('\n');
            }
            let start = body.len() as u64;
            let text = line.as_str().unwrap().to_owned();
            body.push_str(&text);
            Passage {
                text,
                start,
                end: body.len() as u64,
                preformatted: false,
            }
        })
        .collect();
    Page {
        url: row["url"].as_str().unwrap().into(),
        title: row["title"].as_str().unwrap().into(),
        page_sha256: Sha256::digest(body.as_bytes())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect(),
        retrieved_at: 0,
        passages,
    }
}

fn project(row: &Value) -> Page {
    let source = &row["pages"][0];
    let bytes = std::fs::read(row["path"].as_str().unwrap()).unwrap();
    let limits = sourcier::Limits {
        page: 4194304,
        url: 8192,
        passage: 240,
        depth: 128,
        attributes: 1024,
        links: 10000,
    };
    let doc = sourcier::extract(
        &bytes,
        source["url"].as_str().unwrap(),
        row["time"].as_i64().unwrap(),
        limits,
    )
    .unwrap();
    assert_eq!(doc.page_sha256, source["page_sha256"]);
    let passages = doc
        .passages
        .into_iter()
        .map(|p| Passage {
            text: p.text,
            start: p.start as u64,
            end: p.end as u64,
            preformatted: p.preformatted,
        })
        .collect();
    Page {
        url: doc.url,
        title: doc.title,
        page_sha256: doc.page_sha256,
        retrieved_at: doc.retrieved_at,
        passages,
    }
}

fn main() {
    let dir = std::env::args().nth(1).unwrap();
    let path = Path::new(&dir);
    assert!(!path.exists(), "use a new destination");
    let mut writer = Writer::open(path, &Settings::default()).unwrap();
    for line in io::stdin().lines() {
        let row: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let page = if row.get("path").is_some() {
            project(&row)
        } else {
            synthetic(&row)
        };
        writer.replace(page).unwrap();
    }
    writer.commit().unwrap();
}
