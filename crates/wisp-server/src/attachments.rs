use chrono::{DateTime, SecondsFormat, Utc};
use serde::Serialize;
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::{Duration, SystemTime},
};
use url::Url;
use uuid::Uuid;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AttachmentDescriptor {
    pub(crate) file_url: String,
    pub(crate) file_name: String,
    pub(crate) file_type: &'static str,
    pub(crate) mime_type: &'static str,
    pub(crate) file_size: usize,
    pub(crate) expires_at: String,
}

#[derive(Clone)]
pub(crate) struct CachedAttachment {
    pub(crate) bytes: Arc<[u8]>,
    pub(crate) mime_type: &'static str,
    pub(crate) download_name: &'static str,
}

struct CacheEntry {
    attachment: CachedAttachment,
    created_at: SystemTime,
    expires_at: SystemTime,
}

struct CacheState {
    entries: HashMap<String, CacheEntry>,
    bytes: usize,
}

pub(crate) struct AttachmentCache {
    public_base_url: Url,
    ttl: Duration,
    max_bytes: usize,
    state: Mutex<CacheState>,
}

impl AttachmentCache {
    pub(crate) fn new(
        public_base_url: &str,
        ttl: Duration,
        max_bytes: usize,
    ) -> anyhow::Result<Self> {
        let mut public_base_url = Url::parse(public_base_url)
            .map_err(|error| anyhow::anyhow!("WISP_PUBLIC_BASE_URL: {error}"))?;
        if public_base_url.scheme() != "https"
            || public_base_url.host_str().is_none()
            || !public_base_url.username().is_empty()
            || public_base_url.password().is_some()
            || public_base_url.query().is_some()
            || public_base_url.fragment().is_some()
        {
            return Err(anyhow::anyhow!(
                "WISP_PUBLIC_BASE_URL must be a credential-free HTTPS origin"
            ));
        }
        public_base_url.set_path("/");
        Ok(Self {
            public_base_url,
            ttl,
            max_bytes,
            state: Mutex::new(CacheState {
                entries: HashMap::new(),
                bytes: 0,
            }),
        })
    }

    pub(crate) fn insert(
        &self,
        bytes: Vec<u8>,
        file_name: &str,
        file_type: &'static str,
        mime_type: &'static str,
        download_name: &'static str,
    ) -> Option<AttachmentDescriptor> {
        if bytes.is_empty() || bytes.len() > self.max_bytes {
            return None;
        }
        let now = SystemTime::now();
        let expires_at = now.checked_add(self.ttl)?;
        let mut state = self.state.lock().expect("attachment cache mutex poisoned");
        purge_expired(&mut state, now);
        while state.bytes.saturating_add(bytes.len()) > self.max_bytes {
            let Some(oldest) = state
                .entries
                .iter()
                .min_by_key(|(_, entry)| entry.created_at)
                .map(|(token, _)| token.clone())
            else {
                return None;
            };
            remove_entry(&mut state, &oldest);
        }

        let token = Uuid::new_v4().simple().to_string();
        let file_url = self
            .public_base_url
            .join(&format!("attachments/{token}"))
            .ok()?
            .to_string();
        let size = bytes.len();
        state.bytes = state.bytes.saturating_add(size);
        state.entries.insert(
            token,
            CacheEntry {
                attachment: CachedAttachment {
                    bytes: Arc::from(bytes),
                    mime_type,
                    download_name,
                },
                created_at: now,
                expires_at,
            },
        );
        Some(AttachmentDescriptor {
            file_url,
            file_name: file_name.to_string(),
            file_type,
            mime_type,
            file_size: size,
            expires_at: iso8601(expires_at),
        })
    }

    pub(crate) fn get(&self, token: &str) -> Option<CachedAttachment> {
        if token.len() != 32 || !token.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return None;
        }
        let now = SystemTime::now();
        let mut state = self.state.lock().expect("attachment cache mutex poisoned");
        purge_expired(&mut state, now);
        state
            .entries
            .get(token)
            .map(|entry| entry.attachment.clone())
    }
}

fn purge_expired(state: &mut CacheState, now: SystemTime) {
    let expired = state
        .entries
        .iter()
        .filter(|(_, entry)| entry.expires_at <= now)
        .map(|(token, _)| token.clone())
        .collect::<Vec<_>>();
    for token in expired {
        remove_entry(state, &token);
    }
}

fn remove_entry(state: &mut CacheState, token: &str) {
    if let Some(entry) = state.entries.remove(token) {
        state.bytes = state.bytes.saturating_sub(entry.attachment.bytes.len());
    }
}

fn iso8601(value: SystemTime) -> String {
    let value: DateTime<Utc> = value.into();
    value.to_rfc3339_opts(SecondsFormat::Secs, true)
}

pub(crate) fn sources_csv<'a>(
    tools: impl IntoIterator<Item = &'a String>,
    identifiers: impl IntoIterator<Item = &'a String>,
) -> Vec<u8> {
    let mut csv = String::from("kind,name,value\r\n");
    for tool in tools {
        csv.push_str("database_tool,");
        csv.push_str(&csv_field(tool));
        csv.push_str(",\r\n");
    }
    for identifier in identifiers {
        let (name, value) = identifier
            .split_once(": ")
            .unwrap_or(("identifier", identifier.as_str()));
        csv.push_str("identifier,");
        csv.push_str(&csv_field(name));
        csv.push(',');
        csv.push_str(&csv_field(value));
        csv.push_str("\r\n");
    }
    let mut bytes = vec![0xef, 0xbb, 0xbf];
    bytes.extend_from_slice(csv.as_bytes());
    bytes
}

fn csv_field(value: &str) -> String {
    if value.contains(|character| matches!(character, ',' | '"' | '\r' | '\n')) {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cache_is_bounded_and_expires() {
        let cache =
            AttachmentCache::new("https://api.example.edu", Duration::from_millis(1), 4).unwrap();
        let descriptor = cache
            .insert(
                b"test".to_vec(),
                "report.md",
                "text",
                "text/markdown; charset=utf-8",
                "wisp-report.md",
            )
            .unwrap();
        let token = descriptor.file_url.rsplit('/').next().unwrap();
        assert!(cache.get(token).is_some());
        std::thread::sleep(Duration::from_millis(3));
        assert!(cache.get(token).is_none());
        assert!(cache
            .insert(
                b"large".to_vec(),
                "large.md",
                "text",
                "text/markdown; charset=utf-8",
                "large.md",
            )
            .is_none());
    }

    #[test]
    fn csv_escapes_values_and_has_utf8_bom() {
        let tools = ["pubmed,search".to_string()];
        let identifiers = ["DOI: 10.1/\"quoted\"".to_string()];
        let bytes = sources_csv(&tools, &identifiers);
        assert_eq!(&bytes[..3], &[0xef, 0xbb, 0xbf]);
        let text = String::from_utf8(bytes[3..].to_vec()).unwrap();
        assert!(text.contains("\"pubmed,search\""));
        assert!(text.contains("\"10.1/\"\"quoted\"\"\""));
    }
}
