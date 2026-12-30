//! Downloads over HTTPS, with the system's own TLS. The program only goes online for the translation and for the tools that make the HD art.
use crate::Result;
use std::{io::Read, path::Path, time::Duration};
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

fn agent(whole: Option<Duration>) -> ureq::Agent {
    let tls = TlsConfig::builder().provider(TlsProvider::NativeTls).root_certs(RootCerts::PlatformVerifier).build();
    let quiet = Some(Duration::from_secs(30));
    ureq::Agent::config_builder()
        .tls_config(tls)
        .https_only(true)
        .user_agent("prisma-illya")
        .timeout_global(whole)
        .timeout_connect(quiet)
        .timeout_recv_response(quiet)
        .build()
        .into()
}

/// A small file, of a size at most.
pub fn get(url: &str, most: u64) -> Result<Vec<u8>> {
    Ok(agent(Some(Duration::from_secs(60))).get(url).call()?.body_mut().with_config().limit(most).read_to_vec()?)
}

/// A large file of a known size and SHA-256, which nothing else passes for. `on` hears how many bytes came, and says whether to go on.
pub fn get_known(url: &str, size: usize, sha256: &str, on: impl Fn(usize) -> bool) -> Result<Vec<u8>> {
    let mut response = agent(Some(Duration::from_secs(3600))).get(url).call()?;
    let mut from = response.body_mut().with_config().limit(size as u64 + 1).reader();
    let mut bytes = Vec::with_capacity(size);
    let mut part = vec![0; 1 << 16];
    loop {
        let n = from.read(&mut part)?;
        if n == 0 {
            break;
        }
        bytes.extend_from_slice(&part[..n]);
        if !on(bytes.len()) {
            return Err("stopped".into());
        }
    }
    if hash(&bytes) != sha256 {
        return Err(format!("{url} is not the file expected").into());
    }
    Ok(bytes)
}

pub fn hash(bytes: &[u8]) -> String {
    use sha2::Digest;
    sha2::Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

/// The free name beside a folder that its contents are made under, before they take its name.
pub fn beside(folder: &Path, ending: &str) -> std::path::PathBuf {
    folder.with_file_name(format!("{}.{ending}", folder.file_name().unwrap_or_default().to_string_lossy()))
}
