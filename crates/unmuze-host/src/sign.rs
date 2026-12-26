//! Is this file from the people who hold the release key?

use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use minisign_verify::{PublicKey, Signature};
use ring::digest::{Context, SHA256};

/// Key 6B24FB761C9A8429, from the updater of 0.5. Every copy out there trusts it, so it can only
/// change by a release that is still signed with it.
const RELEASE_KEY: &str = "RWQphJocdvskazoSbzBxojEqfisbC/iFtcKvsNxZVIQmxZ4AcCrSkmoK";

/// A file that carried a good signature, and the hash of the bytes it had then.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Verified {
    path: PathBuf,
    /// Lower-case hex.
    pub(crate) sha256: String,
}

impl Verified {
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The file still holds what was signed. Time passes between the check and the install.
    pub(crate) fn check_again(&self, at: &Path) -> Result<(), String> {
        if read_through(at, |_| ())? == self.sha256 {
            Ok(())
        } else {
            Err(changed())
        }
    }
}

pub(crate) fn changed() -> String {
    "The update changed after it was checked, so it was not installed.".to_owned()
}

/// Checks the file at `path`. `signature` is what `latest.json` holds: the whole `.sig` text in
/// base64.
///
/// Nobody signs `latest.json` itself, so an old package could stand there under a new number, or
/// this version once more. The version in the signed comment decides, and it must be a newer one.
/// The kind of package needs no such word: the signed file begins with its mark.
pub fn verify(path: &Path, signature: &str) -> Result<Verified, String> {
    verify_with(RELEASE_KEY, env!("CARGO_PKG_VERSION"), path, signature)
}

fn verify_with(key: &str, running: &str, path: &Path, signature: &str) -> Result<Verified, String> {
    let wrong = || "The update is not signed by Unmuze, so it was not installed.".to_owned();
    let key = PublicKey::from_base64(key).map_err(|_| wrong())?;
    let text = STANDARD.decode(signature.trim()).map_err(|_| wrong())?;
    let text = String::from_utf8(text).map_err(|_| wrong())?;
    let signature = Signature::decode(&text).map_err(|_| wrong())?;
    // Refuses the old kind of signature, which would need the whole file in memory.
    let mut check = key.verify_stream(&signature).map_err(|_| wrong())?;
    let sha256 = read_through(path, |part| check.update(part))?;
    check.finalize().map_err(|_| wrong())?;
    if !is_newer(signature.trusted_comment(), running) {
        return Err("The update is no newer than this Unmuze, so it was not installed.".to_owned());
    }
    Ok(Verified {
        path: path.to_owned(),
        sha256,
    })
}

/// Whether the signed comment names a version after the one that runs. No version is none.
fn is_newer(comment: &str, running: &str) -> bool {
    let mut fields = comment.split('\t');
    fields.find_map(|field| numbers(field.strip_prefix("version:")?)) > numbers(running)
}

/// `1.2.3`, and whether that is the finished one: `1.2.3-beta.1` comes before it.
fn numbers(version: &str) -> Option<([u32; 3], bool)> {
    let version = version.split('+').next()?;
    let (main, finished) = match version.split_once('-') {
        Some((main, _)) => (main, false),
        None => (version, true),
    };
    let mut parts = main.split('.');
    let mut number = || parts.next()?.parse().ok();
    let numbers = [number()?, number()?, number()?];
    parts.next().is_none().then_some((numbers, finished))
}

/// Hands over the whole file in parts, and gives back its sha256.
fn read_through(path: &Path, mut each: impl FnMut(&[u8])) -> Result<String, String> {
    let failed = |error| format!("The update could not be read: {error}.");
    let mut file = File::open(path).map_err(failed)?;
    let mut hash = Context::new(&SHA256);
    let mut chunk = vec![0; 64 * 1024];
    loop {
        let got = file.read(&mut chunk).map_err(failed)?;
        match chunk.get(..got) {
            Some(part) if !part.is_empty() => {
                hash.update(part);
                each(part);
            }
            _ => return Ok(crate::hex(hash.finish().as_ref())),
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::fs;

    // The secret half of this key is gone. `GOOD` is for version 1.2.3.
    const KEY: &str = "RWSmJSN5F7kdC1iTiBtlTxr4CwnDAhEiiEd2pdl7yy9tlsDiQ2RB1t7/";
    const SIGNED: &[u8] = b"an update of Unmuze\n";
    const GOOD: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZSBmcm9tIHRoZSB0ZXN0cwpSVVNtSlNONUY3a2RDOVlSQVk1SXpoMjVhWjUwT1hOQi8zNVQ4Z3hXYWpzNXhoRkdicDEzTVJqQlRrNjEwNzZpMXRTdzRkZXpleHVaZjBoRi9vTHdYaE9oUHI5T2w2azcxQW89CnRydXN0ZWQgY29tbWVudDogdGltZXN0YW1wOjEJZmlsZTpmCXZlcnNpb246MS4yLjMKVGEzYTNHdUx1VDc5YjJxS2d5N20zUmt5dngydjBZKzJCNmt6VThkMUIrdWpWczhXRStOQjlVZ1JDQmlDUnZQZWFkQ3BLdnhmN0RyQlA1VFRBblVEQnc9PQo=";
    const NO_VERSION: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZSBmcm9tIHRoZSB0ZXN0cwpSVVNtSlNONUY3a2RDOVlSQVk1SXpoMjVhWjUwT1hOQi8zNVQ4Z3hXYWpzNXhoRkdicDEzTVJqQlRrNjEwNzZpMXRTdzRkZXpleHVaZjBoRi9vTHdYaE9oUHI5T2w2azcxQW89CnRydXN0ZWQgY29tbWVudDogdGltZXN0YW1wOjEJZmlsZTpmCjkyQWhzMXl4ZjFmL2U2TjM1ZG15OVZhQ2RRWTdwTzFXcGM3RWdidm1PZGJsNHB2MjN0ZHVocm16aDFYTmhqMXN3cmJRZDgxbllPVE1jRUMwV250ekR3PT0K";
    const OLD_KIND: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZSBmcm9tIHRoZSB0ZXN0cwpSV1NtSlNONUY3a2RDN0ErS2YzQy9xTjdkc3I1djl3dENGaHZWQ0dGYmhwaDFpTkJGSUtxTzdUby92YXo2dGt5VnE5blMrNHF6WGFuWHgxZkdIaWlYcENBbjNBSVR0V0NWUUk9CnRydXN0ZWQgY29tbWVudDogdGltZXN0YW1wOjEJZmlsZTpmCXZlcnNpb246MS4yLjMKN1A1YmhkMUZyZVZqb09FZGpSNTJQYlhJQ0xMTy90NUFEM2F6azRab1l6azFrNlEzOEFHRTc4bjhFYkdWNm5tQkV4Mmh6bjNFVGdZNjlUb0ZvNzQzQmc9PQo=";
    const RUNNING: &str = "1.2.2";
    /// Of `Unmuze_0.6.0_amd64.deb`.
    const RELEASED_LATER: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZSBmcm9tIHRhdXJpIHNlY3JldCBrZXkKUlVRcGhKb2NkdnNrYTY5c2NNMHMvS3ZsT1JnbElUNmo2S1RuNnRXNmNEL1oxdmpPbmxwdGEvMStDanNhMWFSQitvbzUweGdsUlVvUVl6cFpLUGtzWWtWY2o1bkpWL1cyemdBPQp0cnVzdGVkIGNvbW1lbnQ6IHRpbWVzdGFtcDoxNzk4MjM3MDE1CWZpbGU6VW5tdXplXzAuNi4wX2FtZDY0LmRlYgl2ZXJzaW9uOjAuNi4wCnltdkJGNHF5Q1BqeFlwRWJpdU0zdzJWWHZzRUd0VDhFTHpZT3k0UW1vY0VhNVQzR0Y0Z2pMeUF2dWl3amdleHY0eXAxYzNoTlBEblY3ZUJBdEl0RUF3PT0K";
    /// Of `Unmuze_0.5.3_amd64.deb`.
    const RELEASED: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZSBmcm9tIHRhdXJpIHNlY3JldCBrZXkKUlVRcGhKb2NkdnNrYXkrU3p4RDNIL0UzVGtaNFFWaFlTNWlGcGZIdXk4eFZPVTArNnc1a0FXbjI1YUlwUkZodXMyYjY1VzN0RzRFbkNUbG5HOWJ4Qlppd3NXVDlzS0xrMHdrPQp0cnVzdGVkIGNvbW1lbnQ6IHRpbWVzdGFtcDoxNzgxNzY0ODExCWZpbGU6VW5tdXplXzAuNS4zX2FtZDY0LmRlYgpWSWg1WXZKaDhrdUgxd3IrRXZMTGRrUEJDV1M0WCtObExSbkpVWTk0L1ZvUnhQZnlTc0ordVFSNkpVRHU4NEV0R1RSTUxqaVJzeWVmNGU0V3g2STFEUT09Cg==";

    /// A checked file for the tests of the installer, whatever is in it.
    pub(crate) fn checked(path: &Path) -> Verified {
        Verified {
            path: path.to_owned(),
            sha256: crate::hex(&crate::sha256(&fs::read(path).unwrap())),
        }
    }

    fn file(name: &str, bytes: &[u8]) -> PathBuf {
        let path = std::env::temp_dir().join(format!("unmuze-sign-{}-{name}", std::process::id()));
        fs::write(&path, bytes).unwrap();
        path
    }

    #[test]
    fn a_good_signature_counts_until_the_file_changes() {
        let path = file("good", SIGNED);
        let verified = verify_with(KEY, RUNNING, &path, GOOD).unwrap();
        assert_eq!(verified.path(), path);
        assert_eq!(verified, checked(&path));
        verified.check_again(&path).unwrap();
        fs::write(&path, b"an update of Unmuzf\n").unwrap();
        verified.check_again(&path).unwrap_err();
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn anything_else_is_refused() {
        let good = file("signed", SIGNED);
        let mut other = SIGNED.to_vec();
        other[3] ^= 1;
        let other = file("other", &other);
        let empty = file("empty", b"");
        for (key, path, signature) in [
            (KEY, &other, GOOD),
            (KEY, &empty, GOOD),
            (RELEASE_KEY, &good, GOOD),
            (KEY, &good, RELEASED),
            (KEY, &good, OLD_KIND),
            (KEY, &good, ""),
            (KEY, &good, "%"),
            (KEY, &good, "dW50cnVzdGVk"),
            (KEY, &good, GOOD.get(..GOOD.len() - 40).unwrap()),
        ] {
            let error = verify_with(key, RUNNING, path, signature).unwrap_err();
            assert!(error.contains("not signed"), "{error}");
        }
        verify_with(KEY, RUNNING, Path::new("/no/such/file"), GOOD).unwrap_err();
        for path in [good, other, empty] {
            fs::remove_file(path).unwrap();
        }
    }

    #[test]
    fn only_a_newer_version_is_taken_whatever_the_index_says() {
        let path = file("older", SIGNED);
        for running in ["0.6.0", "1.2.2", "1.2.3-beta.1", "1.2.3-rc.1+5"] {
            verify_with(KEY, running, &path, &format!(" {GOOD}\n")).unwrap();
        }
        for running in ["1.2.3", "1.2.3+5", "1.2.4-beta.1", "1.10.0", "2.0.0"] {
            let error = verify_with(KEY, running, &path, GOOD).unwrap_err();
            assert!(error.contains("no newer"), "{error}");
        }
        verify_with(KEY, "0.0.0", &path, NO_VERSION).unwrap_err();
        assert!(numbers(env!("CARGO_PKG_VERSION")).is_some());
        for odd in ["", "1", "1.2", "1.2.3.4", "1.2.x", "1..3", "1.2.-3"] {
            assert_eq!(numbers(odd), None, "{odd}");
        }
        fs::remove_file(path).unwrap();
    }

    /// No byte of the signature text may change, except the comment that nobody vouches for.
    #[test]
    fn a_changed_signature_is_refused() {
        let path = file("changed", SIGNED);
        let text = STANDARD.decode(GOOD).unwrap();
        let vouched = text.iter().position(|byte| *byte == b'\n').unwrap();
        for at in vouched + 1..text.len() - 1 {
            let mut text = text.clone();
            text[at] ^= 1;
            let changed = STANDARD.encode(&text);
            assert!(
                verify_with(KEY, RUNNING, &path, &changed).is_err(),
                "byte {at}"
            );
        }
        fs::remove_file(path).unwrap();
    }

    /// The second signature in the file covers the first one and the comment, so a real one proves
    /// every letter of the key without the package it belongs to. What 0.6.0 signed has the
    /// version, as `xtask/src/release.rs` still writes it; 0.5.3 took updates without one.
    #[test]
    fn the_release_key_signed_what_is_out_there() {
        assert_eq!(released(RELEASED).matches("version:").count(), 0);
        let later = released(RELEASED_LATER);
        for (running, newer) in [("0.5.3", true), ("0.6.0", false), ("0.6.1", false)] {
            assert_eq!(is_newer(&later, running), newer, "{running}");
        }
        let next = later.replace("0.6.0", "0.6.1");
        assert!(is_newer(&next, "0.6.0") && !is_newer(&next, "0.6.1"));
    }

    /// The comment of a signature that the release key made.
    fn released(signature: &str) -> String {
        use ring::signature::{ED25519, UnparsedPublicKey};
        let text = String::from_utf8(STANDARD.decode(signature).unwrap()).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        // Two letters for the kind and eight bytes for the name of the key come first.
        let key = STANDARD.decode(RELEASE_KEY).unwrap();
        let first = STANDARD.decode(lines[1]).unwrap();
        assert_eq!(key[2..10], first[2..10]);
        let mut covered = first[10..].to_vec();
        let comment = lines[2].strip_prefix("trusted comment: ").unwrap();
        covered.extend_from_slice(comment.as_bytes());
        let second = STANDARD.decode(lines[3]).unwrap();
        UnparsedPublicKey::new(&ED25519, &key[10..])
            .verify(&covered, &second)
            .unwrap();
        comment.to_owned()
    }
}
