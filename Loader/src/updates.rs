#[cfg(windows)]
use sha2::{Digest, Sha256};
use std::{io, process::Command};

const HOST: &str = "https://raw.githubusercontent.com/SK3DCODER/WiRusto/main/release-catalog";
#[derive(Clone, Debug)]
pub struct Release {
    pub version: String,
    #[cfg_attr(not(windows), allow(dead_code))]
    hash: String,
}
fn valid_version(s: &str) -> bool {
    let pieces = s.split('.').collect::<Vec<_>>();
    pieces.len() == 3
        && pieces.iter().all(|piece| {
            !piece.is_empty() && piece.len() <= 5 && piece.bytes().all(|b| b.is_ascii_digit())
        })
}
fn parse(data: &str) -> Vec<Release> {
    let mut versions = Vec::new();
    for line in data.lines().take(50) {
        let Some((version, hash)) = line.split_once(' ') else {
            continue;
        };
        if valid_version(version)
            && hash.len() == 64
            && hash.bytes().all(|b| b.is_ascii_hexdigit())
            && !versions.iter().any(|r: &Release| r.version == version)
        {
            versions.push(Release {
                version: version.into(),
                hash: hash.to_ascii_lowercase(),
            });
        }
    }
    versions.sort_by_cached_key(|r| {
        std::cmp::Reverse(
            r.version
                .split('.')
                .flat_map(str::parse::<u32>)
                .collect::<Vec<_>>(),
        )
    });
    versions
}
fn fetch(suffix: &str, limit: usize) -> io::Result<Vec<u8>> {
    #[cfg(windows)]
    let mut client = {
        use std::os::windows::process::CommandExt;
        let system = crate::native::originals()?[2].with_file_name("curl.exe");
        let mut client = Command::new(system);
        client.creation_flags(0x08000000);
        client
    };
    #[cfg(not(windows))]
    let mut client = Command::new("curl");
    use std::io::Read;
    let mut child = client
        .args([
            "-q",
            "--fail",
            "--silent",
            "--show-error",
            "--proto",
            "=https",
            "--connect-timeout",
            "8",
            "--max-time",
            "30",
            "--max-filesize",
            &limit.to_string(),
            &format!("{HOST}/{suffix}"),
        ])
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()?;
    let mut bytes = Vec::new();
    let read = child
        .stdout
        .take()
        .unwrap()
        .take(limit as u64 + 1)
        .read_to_end(&mut bytes);
    if read.is_err() || bytes.len() > limit {
        let _ = child.kill();
        let _ = child.wait();
        return Err(io::Error::other("Недопустимый размер ответа"));
    }
    if !child.wait()?.success() {
        return Err(io::Error::other("Не удалось получить данные GitHub"));
    }
    Ok(bytes)
}
pub fn list() -> io::Result<Vec<Release>> {
    let catalog = fetch("versions.txt", 16 * 1024)?;
    Ok(parse(
        &String::from_utf8(catalog).map_err(io::Error::other)?,
    ))
}
#[cfg(windows)]
pub fn download(release: &Release) -> io::Result<Vec<u8>> {
    let data = fetch(&format!("{}/apps.wrb", release.version), 20 * 1024 * 1024)?;
    if format!("{:x}", Sha256::digest(&data)) != release.hash {
        return Err(io::Error::other("Контрольная сумма пакета не совпала"));
    }
    Ok(data)
}
#[cfg(any(windows, test))]
pub fn payload(mut data: &[u8]) -> io::Result<[&[u8]; 5]> {
    data = data
        .strip_prefix(b"WIRUSTO1")
        .ok_or(io::ErrorKind::InvalidData)?;
    let mut apps = [&[][..]; 5];
    for app in &mut apps {
        let (len, rest) = data
            .split_at_checked(4)
            .ok_or(io::ErrorKind::UnexpectedEof)?;
        let n = u32::from_le_bytes(len.try_into().unwrap()) as usize;
        let (item, remaining) = rest
            .split_at_checked(n)
            .ok_or(io::ErrorKind::UnexpectedEof)?;
        *app = item;
        data = remaining;
    }
    if !data.is_empty() {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(apps)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_invalid_update_paths_and_short_packages() {
        let hash = "1".repeat(64);
        let releases = parse(&format!(
            "2.1.0 {hash}\n../a {hash}\n1.2.0 {hash}\n1.8.0 bad"
        ));
        assert_eq!(
            releases
                .iter()
                .map(|r| r.version.as_str())
                .collect::<Vec<_>>(),
            ["2.1.0", "1.2.0"]
        );
        assert!(payload(b"WIRUSTO1\x01").is_err());
    }
}
