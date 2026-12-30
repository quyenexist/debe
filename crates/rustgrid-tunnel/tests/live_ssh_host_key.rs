//! Host key checks against a real SSH server. Ignored by default; run with
//! `RUSTGRID_SSH_PASSWORD=... cargo test -p rustgrid-tunnel -- --ignored`.
//!
//! The server must allow password login and TCP forwarding to its own SSH port, and hold both an
//! Ed25519 and an RSA host key. `RUSTGRID_SSH_HOST` (127.0.0.1), `RUSTGRID_SSH_PORT` (2222),
//! `RUSTGRID_SSH_USER` (tester) and `RUSTGRID_SSH_INNER_PORT` (22, as the server sees itself).

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

use rustgrid_core::{
    Error, SshHostKey, SshHostKeyIssue, TunnelKind, TunnelLayer, set_ssh_host_key_lookup,
};
use rustgrid_tunnel::Tunnel;
use tokio::io::AsyncReadExt;

static TRUSTED: LazyLock<Mutex<HashMap<String, SshHostKey>>> = LazyLock::new(Default::default);

fn env(name: &str, default: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| default.to_string())
}

fn layer(host: &str, port: u16, password: &str) -> TunnelLayer {
    TunnelLayer {
        host: host.to_string(),
        port,
        username: env("RUSTGRID_SSH_USER", "tester"),
        password: password.to_string(),
        ..TunnelLayer::new(TunnelKind::Ssh)
    }
}

fn issue(result: rustgrid_core::Result<Tunnel>) -> SshHostKeyIssue {
    match result {
        Err(Error::SshHostKey(issue)) => *issue,
        Err(error) => panic!("expected a host key issue, got {error:?}"),
        Ok(_) => panic!("the server was accepted"),
    }
}

fn trust(host: &str, key: SshHostKey) {
    TRUSTED.lock().unwrap().insert(host.to_string(), key);
}

#[tokio::test]
#[ignore = "needs an SSH server"]
async fn only_the_trusted_host_key_is_accepted() {
    let password = std::env::var("RUSTGRID_SSH_PASSWORD").expect("RUSTGRID_SSH_PASSWORD");
    let host = env("RUSTGRID_SSH_HOST", "127.0.0.1");
    let port: u16 = env("RUSTGRID_SSH_PORT", "2222").parse().unwrap();
    let inner: u16 = env("RUSTGRID_SSH_INNER_PORT", "22").parse().unwrap();
    let name = format!("{host}:{port}");
    let start = |layers: Vec<TunnelLayer>| Tunnel::start(layers, "127.0.0.1".to_string(), inner);
    let good = || layer(&host, port, &password);

    // No lookup installed: unknown, and the wrong password never gets a chance to be rejected.
    let unknown = issue(start(vec![layer(&host, port, "wrong")]).await);
    assert_eq!(unknown.host, name);
    assert_eq!(unknown.trusted, None);
    assert!(unknown.offered.fingerprint.starts_with("SHA256:"));

    set_ssh_host_key_lookup(|host| match host {
        "broken:22" => Err("damaged".to_string()),
        _ => Ok(TRUSTED.lock().unwrap().get(host).cloned()),
    });
    assert_eq!(issue(start(vec![good()]).await), unknown);

    // A changed key names both.
    let stale = SshHostKey {
        fingerprint: "SHA256:stale".to_string(),
        ..unknown.offered.clone()
    };
    trust(&name, stale.clone());
    let changed = issue(start(vec![good()]).await);
    assert_eq!(changed.trusted, Some(stale));
    assert_eq!(changed.offered, unknown.offered);

    // Trusted: the tunnel carries data, on the first and on a later connection.
    trust(&name, unknown.offered.clone());
    let tunnel = start(vec![good()]).await.expect("trusted server");
    for _ in 0..2 {
        let mut client = tokio::net::TcpStream::connect(("127.0.0.1", tunnel.local_port()))
            .await
            .unwrap();
        let mut banner = [0u8; 4];
        client.read_exact(&mut banner).await.unwrap();
        assert_eq!(&banner, b"SSH-");
    }

    // Credentials are only judged once the key is trusted.
    assert!(matches!(
        start(vec![layer(&host, port, "wrong")]).await,
        Err(Error::Connection(_))
    ));

    // The server's second key keeps working when that is the one trusted earlier.
    trust(
        &name,
        SshHostKey {
            algorithm: "ssh-rsa".to_string(),
            fingerprint: "SHA256:stale".to_string(),
        },
    );
    let rsa = issue(start(vec![good()]).await).offered;
    assert_eq!(rsa.algorithm, "ssh-rsa");
    assert_ne!(rsa.fingerprint, unknown.offered.fingerprint);
    trust(&name, rsa);
    start(vec![good()]).await.expect("trusted RSA key");

    // A server behind another one is trusted under the whole path.
    let nested = || vec![good(), layer("127.0.0.1", inner, &password)];
    let second = issue(start(nested()).await);
    assert_eq!(second.host, format!("{name} > 127.0.0.1:{inner}"));
    trust(&second.host, second.offered);
    start(nested()).await.expect("trusted nested server");
}
