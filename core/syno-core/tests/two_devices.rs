//! Dois dispositivos reais no mesmo processo, falando por QUIC.

use std::sync::Arc;
use std::time::Duration;
use syno_core::*;
use syno_protocol::{AppInfo, Capability, DeviceInfo, DeviceStatus, FileAccessError, Media, MediaCommand, Message, Notification, NotificationAction, Peripheral, Peripherals, PhoneControl, Platform};
use tempfile::TempDir;
use tokio::sync::broadcast::Receiver;
use tokio::time::timeout;

const WAIT: Duration = Duration::from_secs(10);

async fn device(name: &str, dir: &TempDir) -> Arc<SynoCore> {
    device_with(name, dir, false).await
}

async fn device_with(name: &str, dir: &TempDir, enable_mdns: bool) -> Arc<SynoCore> {
    start(SynoConfig { enable_mdns, ..config(name, dir) }).await
}

fn config(name: &str, dir: &TempDir) -> SynoConfig {
    SynoConfig {
        device_name: name.into(),
        platform: Platform::Linux,
        data_dir: dir.path().to_string_lossy().into_owned(),
        downloads_dir: dir.path().join("recebidos").to_string_lossy().into_owned(),
        allowed_capabilities: Capability::implemented(),
        enable_mdns: false,
        auto_connect: false,
        ..Default::default()
    }
}

async fn start(config: SynoConfig) -> Arc<SynoCore> {
    let core = SynoCore::new(config).await.unwrap();
    core.start().await.unwrap();
    core
}

async fn pair(a: &SynoCore, b: &SynoCore) -> DeviceInfo {
    let offer = a.start_pairing().await.unwrap();
    let addr = a.transport().local_addr().await.unwrap();
    b.transport().pair_by_code_at(addr, &offer.code).await.unwrap()
}

fn text(content: &str) -> Message {
    Message::ClipboardText { content: content.into(), timestamp: chrono::Utc::now() }
}

async fn next_text(events: &mut Receiver<CoreEvent>) -> String {
    timeout(WAIT, async {
        loop {
            if let CoreEvent::Message { message, .. } = events.recv().await.unwrap() {
                if let Message::ClipboardText { content, .. } = *message {
                    return content;
                }
            }
        }
    })
    .await
    .expect("texto não chegou")
}

fn wrong(code: &str) -> String {
    format!("{:06}", (code.parse::<u32>().unwrap() + 1) % 1_000_000)
}

#[tokio::test(flavor = "multi_thread")]
async fn pairs_by_code_and_exchanges_text_both_ways() {
    let (da, db) = (TempDir::new().unwrap(), TempDir::new().unwrap());
    let (a, b) = (device("a", &da).await, device("b", &db).await);
    let (mut ea, mut eb) = (a.subscribe(), b.subscribe());

    let seen_by_b = pair(&a, &b).await;
    let seen_by_a = a.get_paired_devices().await.unwrap().remove(0);
    assert_eq!((seen_by_b.name.as_str(), seen_by_a.name.as_str()), ("a", "b"));
    assert_eq!(seen_by_b.id, a.identity().get_identity().await.unwrap().id);

    b.send_message(seen_by_b.id, text("olá")).await.unwrap();
    b.confirm_delivery(seen_by_b.id, WAIT).await.unwrap();
    assert_eq!(next_text(&mut ea).await, "olá");

    a.send_message(seen_by_a.id, text("oi de volta")).await.unwrap();
    assert_eq!(next_text(&mut eb).await, "oi de volta");
}

#[tokio::test(flavor = "multi_thread")]
async fn pairs_by_qr() {
    let (da, db) = (TempDir::new().unwrap(), TempDir::new().unwrap());
    let (a, b) = (device("a", &da).await, device("b", &db).await);
    let offer = a.start_pairing().await.unwrap();
    let paired = b.pair_by_qr(offer.ticket.into_bytes()).await.unwrap();
    assert_eq!(paired.name, "a");
    assert_eq!(b.connected_devices().await, vec![paired.id]);
}

#[tokio::test(flavor = "multi_thread")]
async fn wrong_code_is_refused_and_attempts_are_limited() {
    let (da, db) = (TempDir::new().unwrap(), TempDir::new().unwrap());
    let (a, b) = (device("a", &da).await, device("b", &db).await);
    let offer = a.start_pairing().await.unwrap();
    let addr = a.transport().local_addr().await.unwrap();
    let bad = wrong(&offer.code);

    for _ in 0..5 {
        let e = b.transport().pair_by_code_at(addr.clone(), &bad).await.unwrap_err();
        assert!(matches!(e, SynoError::Pairing(PairingError::WrongSecret)), "{e}");
    }
    // Depois de cinco erros nem o código certo serve.
    let e = b.transport().pair_by_code_at(addr, &offer.code).await.unwrap_err();
    assert!(matches!(e, SynoError::Pairing(PairingError::NotPairing)), "{e}");
    assert!(a.get_paired_devices().await.unwrap().is_empty());
    assert!(b.get_paired_devices().await.unwrap().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn code_works_only_once() {
    let (da, db, dc) = (TempDir::new().unwrap(), TempDir::new().unwrap(), TempDir::new().unwrap());
    let (a, b, c) = (device("a", &da).await, device("b", &db).await, device("c", &dc).await);
    let offer = a.start_pairing().await.unwrap();
    let addr = a.transport().local_addr().await.unwrap();
    b.transport().pair_by_code_at(addr.clone(), &offer.code).await.unwrap();
    let e = c.transport().pair_by_code_at(addr, &offer.code).await.unwrap_err();
    assert!(matches!(e, SynoError::Pairing(PairingError::NotPairing)), "{e}");
}

#[tokio::test(flavor = "multi_thread")]
async fn stays_paired_after_restart() {
    let (da, db) = (TempDir::new().unwrap(), TempDir::new().unwrap());
    let (a, b) = (device("a", &da).await, device("b", &db).await);
    let id = pair(&a, &b).await.id;
    a.stop().await.unwrap();
    b.stop().await.unwrap();
    drop((a, b));
    // As tarefas em segundo plano soltam o banco logo após o encerramento.
    tokio::time::sleep(Duration::from_secs(1)).await;

    let (a, b) = (device("a", &da).await, device("b", &db).await);
    let mut ea = a.subscribe();
    b.transport().remember_addr(a.transport().local_addr().await.unwrap()).await.unwrap();
    b.connect_device(id).await.unwrap();
    b.send_message(id, text("voltei")).await.unwrap();
    assert_eq!(next_text(&mut ea).await, "voltei");
}

#[tokio::test(flavor = "multi_thread")]
async fn removed_device_is_disconnected_and_refused() {
    let (da, db) = (TempDir::new().unwrap(), TempDir::new().unwrap());
    let (a, b) = (device("a", &da).await, device("b", &db).await);
    let a_id = pair(&a, &b).await.id;
    let b_id = a.get_paired_devices().await.unwrap()[0].id;
    let mut eb = b.subscribe();

    a.remove_device(b_id).await.unwrap();
    timeout(WAIT, async {
        while !matches!(eb.recv().await.unwrap(), CoreEvent::Disconnected { .. }) {}
    }).await.unwrap();
    let e = b.connect_device(a_id).await.unwrap_err();
    assert!(matches!(e, SynoError::NotPaired), "{e}");
}

#[tokio::test(flavor = "multi_thread")]
async fn deliver_connects_and_reports_refusal() {
    let (da, db) = (TempDir::new().unwrap(), TempDir::new().unwrap());
    let (a, b) = (device("a", &da).await, device("b", &db).await);
    let a_id = pair(&a, &b).await.id;
    let b_id = a.get_paired_devices().await.unwrap()[0].id;
    b.session_manager().close_session(a_id, 0, "teste").await;
    b.deliver(a_id, text("um"), WAIT).await.unwrap();
    a.toggle_feature(b_id, Capability::ClipboardText, false).await.unwrap();
    let e = b.deliver(a_id, text("dois"), WAIT).await.unwrap_err();
    assert!(matches!(e, SynoError::PermissionDenied(_)), "{e}");
}

#[tokio::test(flavor = "multi_thread")]
async fn disabled_feature_is_refused_by_receiver() {
    let (da, db) = (TempDir::new().unwrap(), TempDir::new().unwrap());
    let (a, b) = (device("a", &da).await, device("b", &db).await);
    let a_id = pair(&a, &b).await.id;
    let b_id = a.get_paired_devices().await.unwrap()[0].id;
    a.toggle_feature(b_id, Capability::ClipboardText, false).await.unwrap();

    let (mut ea, mut eb) = (a.subscribe(), b.subscribe());
    b.send_message(a_id, text("segredo")).await.unwrap();
    b.confirm_delivery(a_id, WAIT).await.unwrap();
    assert!(matches!(eb.try_recv(), Ok(CoreEvent::Refused { capability: Capability::ClipboardText, .. })));
    assert!(ea.try_recv().is_err(), "a mensagem não deveria chegar");
}

#[tokio::test(flavor = "multi_thread")]
async fn simultaneous_dials_leave_a_working_session() {
    let (da, db) = (TempDir::new().unwrap(), TempDir::new().unwrap());
    let (a, b) = (device("a", &da).await, device("b", &db).await);
    let a_id = pair(&a, &b).await.id;
    let b_id = a.get_paired_devices().await.unwrap()[0].id;
    a.transport().remember_addr(b.transport().local_addr().await.unwrap()).await.unwrap();

    for round in 0..5 {
        a.session_manager().close_session(b_id, 0, "teste").await;
        b.session_manager().close_session(a_id, 0, "teste").await;
        let (ra, rb) = tokio::join!(a.connect_device(b_id), b.connect_device(a_id));
        ra.unwrap();
        rb.unwrap();
        tokio::time::sleep(Duration::from_millis(300)).await;
        let mut ea = a.subscribe();
        b.send_message(a_id, text("ainda aqui")).await.unwrap_or_else(|e| panic!("rodada {round}: {e}"));
        assert_eq!(next_text(&mut ea).await, "ainda aqui");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn status_is_requested_and_published_only_while_enabled() {
    let (da, db) = (TempDir::new().unwrap(), TempDir::new().unwrap());
    let (pc, phone) = (device("pc", &da).await, device("phone", &db).await);
    let pc_id = pair(&pc, &phone).await.id;
    let phone_id = pc.get_paired_devices().await.unwrap()[0].id;
    let (mut at_pc, mut at_phone) = (pc.subscribe(), phone.subscribe());
    let status = DeviceStatus {
        battery_level: 78,
        charging: true,
        power_saver: false,
        temperature_celsius: Some(31.5),
        storage_total: 128_000_000_000,
        storage_free: 46_000_000_000,
        memory_total: 8_000_000_000,
        memory_free: 2_900_000_000,
        wifi_dbm: Some(-52),
        peripherals: Some(Peripherals {
            bluetooth_granted: true,
            items: vec![Peripheral { name: "Fone".into(), kind: "headphones".into(), connection: "bluetooth".into(), battery: Some(60) }],
        }),
    };

    pc.send_message(phone_id, Message::DeviceStatusRequest).await.unwrap();
    pc.confirm_delivery(phone_id, WAIT).await.unwrap();
    let asked = std::iter::from_fn(|| at_phone.try_recv().ok())
        .any(|e| matches!(e, CoreEvent::Message { message, .. } if matches!(*message, Message::DeviceStatusRequest)));
    assert!(asked, "o pedido não chegou");

    phone.broadcast(Message::DeviceStatus(status.clone())).await;
    phone.confirm_delivery(pc_id, WAIT).await.unwrap();
    let received = std::iter::from_fn(|| at_pc.try_recv().ok()).find_map(|e| match e {
        CoreEvent::Message { message, .. } => match *message {
            Message::DeviceStatus(s) => Some(s),
            _ => None,
        },
        _ => None,
    });
    assert_eq!(received, Some(status.clone()));

    // Desligado no telefone, nada sai de lá.
    phone.toggle_feature(pc_id, Capability::Battery, false).await.unwrap();
    phone.broadcast(Message::DeviceStatus(status)).await;
    phone.confirm_delivery(pc_id, WAIT).await.unwrap();
    assert!(!std::iter::from_fn(|| at_pc.try_recv().ok()).any(|e| matches!(e, CoreEvent::Message { .. })));
}

/// Dois dispositivos pareados e com o envio de arquivos ligado: (a, b, id de a, id de b).
async fn pair_with_files(da: &TempDir, db: &TempDir) -> (Arc<SynoCore>, Arc<SynoCore>, uuid::Uuid, uuid::Uuid) {
    pair_files_between(device("a", da).await, device("b", db).await).await
}

async fn pair_files_between(a: Arc<SynoCore>, b: Arc<SynoCore>) -> (Arc<SynoCore>, Arc<SynoCore>, uuid::Uuid, uuid::Uuid) {
    let a_id = pair(&a, &b).await.id;
    let b_id = a.get_paired_devices().await.unwrap()[0].id;
    a.toggle_feature(b_id, Capability::FileTransfer, true).await.unwrap();
    b.toggle_feature(a_id, Capability::FileTransfer, true).await.unwrap();
    (a, b, a_id, b_id)
}

fn file_with(dir: &TempDir, name: &str, content: &[u8]) -> std::fs::File {
    let path = dir.path().join(name);
    std::fs::write(&path, content).unwrap();
    std::fs::File::open(path).unwrap()
}

fn received(dir: &TempDir) -> Vec<String> {
    let mut names: Vec<_> = std::fs::read_dir(dir.path().join("recebidos")).into_iter().flatten()
        .map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
    names.sort();
    names
}

async fn next_transfer(events: &mut Receiver<CoreEvent>, wanted: impl Fn(&Transfer) -> bool) -> Transfer {
    timeout(WAIT, async {
        loop {
            if let CoreEvent::Transfer(t) = events.recv().await.unwrap() {
                if wanted(&t) {
                    return t;
                }
            }
        }
    })
    .await
    .expect("transferência não avançou")
}

#[tokio::test(flavor = "multi_thread")]
async fn sends_files_both_ways_while_text_keeps_flowing() {
    let (da, db) = (TempDir::new().unwrap(), TempDir::new().unwrap());
    let (a, b, a_id, b_id) = pair_with_files(&da, &db).await;
    let (mut ea, mut eb) = (a.subscribe(), b.subscribe());
    let big = noise(30_000_000);

    let file = file_with(&da, "vídeo.mp4", &big);
    let (sent, texted) = tokio::join!(a.send_file(b_id, "vídeo.mp4", file), a.deliver(b_id, text("no meio"), WAIT));
    sent.unwrap();
    texted.unwrap();
    let done = next_transfer(&mut eb, |t| t.state != TransferState::Active).await;
    let TransferState::Done { path: Some(path) } = done.state else { panic!("{:?}", done.state) };
    assert!(done.incoming && done.transferred == big.len() as u64);
    assert!(std::fs::read(path).unwrap() == big, "conteúdo diferente");

    b.send_file(a_id, "vazio.txt", file_with(&db, "vazio.txt", b"")).await.unwrap();
    assert!(next_transfer(&mut ea, |t| t.incoming && t.state != TransferState::Active).await.size == 0);
    assert_eq!(received(&da), ["vazio.txt"]);

    a.send_file(b_id, "../../vídeo.mp4", file_with(&da, "x", b"outro")).await.unwrap();
    assert_eq!(received(&db), ["vídeo (1).mp4", "vídeo.mp4"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn files_need_the_feature_on_both_sides() {
    let (da, db) = (TempDir::new().unwrap(), TempDir::new().unwrap());
    let (a, b, a_id, b_id) = pair_with_files(&da, &db).await;

    b.toggle_feature(a_id, Capability::FileTransfer, false).await.unwrap();
    let e = a.send_file(b_id, "a.txt", file_with(&da, "a.txt", b"oi")).await.unwrap_err();
    assert!(matches!(e, SynoError::File(FileError::Disabled)), "{e}");

    a.toggle_feature(b_id, Capability::FileTransfer, false).await.unwrap();
    let e = a.send_file(b_id, "a.txt", file_with(&da, "a.txt", b"oi")).await.unwrap_err();
    assert!(matches!(e, SynoError::PermissionDenied(_)), "{e}");
    assert!(received(&db).is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn either_side_can_cancel_and_nothing_is_left_behind() {
    let (da, db) = (TempDir::new().unwrap(), TempDir::new().unwrap());
    let (a, b, _, b_id) = pair_with_files(&da, &db).await;
    // Esparso: grande o bastante para dar tempo de cancelar.
    let file = std::fs::File::create(da.path().join("enorme")).unwrap();
    file.set_len(20_000_000_000).unwrap();

    for canceller in [&a, &b] {
        let mut events = canceller.subscribe();
        let file = std::fs::File::open(da.path().join("enorme")).unwrap();
        let sender = a.clone();
        let sending = tokio::spawn(async move { sender.send_file(b_id, "enorme", file).await });
        let t = next_transfer(&mut events, |t| t.transferred > 0).await;
        canceller.cancel_transfer(t.id);
        let e = timeout(WAIT, sending).await.unwrap().unwrap().unwrap_err();
        assert!(matches!(e, SynoError::File(FileError::Cancelled)), "{e}");
        next_transfer(&mut events, |t| t.state == TransferState::Failed(FileError::Cancelled)).await;
        timeout(WAIT, async {
            while !received(&db).is_empty() {
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
        }).await.expect("sobrou arquivo parcial");
    }
}

fn noise(len: u32) -> Vec<u8> {
    (0..len).map(|i| (i.wrapping_mul(2_654_435_761) >> 24) as u8).collect()
}

/// `b` manda um arquivo grande para `a`, que some da rede no meio.
async fn interrupted_send(a: &Arc<SynoCore>, b: &Arc<SynoCore>, a_id: uuid::Uuid, dir: &TempDir) -> (tokio::task::JoinHandle<Result<()>>, Transfer, Transfer) {
    let (mut at_a, mut at_b) = (a.subscribe(), b.subscribe());
    let path = dir.path().join("enorme");
    std::fs::File::create(&path).unwrap().set_len(20_000_000_000).unwrap();
    let sender = b.clone();
    let sending = tokio::spawn(async move { sender.send_file(a_id, "enorme", std::fs::File::open(path).unwrap()).await });
    next_transfer(&mut at_a, |t| t.transferred > 0).await;
    a.stop().await.unwrap();
    let waiting = |t: &Transfer| t.state == TransferState::Waiting;
    (sending, next_transfer(&mut at_a, waiting).await, next_transfer(&mut at_b, waiting).await)
}

/// Volta para a rede, em outra porta.
async fn come_back(a: &SynoCore, b: &SynoCore) {
    a.start().await.unwrap();
    b.transport().remember_addr(a.transport().local_addr().await.unwrap()).await.unwrap();
}

fn assert_failed(result: Result<()>, expected: FileError) {
    match result {
        Err(SynoError::File(e)) if e == expected => {}
        other => panic!("esperava {expected:?}, veio {other:?}"),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn interrupted_file_continues_where_it_stopped() {
    let (da, db) = (TempDir::new().unwrap(), TempDir::new().unwrap());
    let (a, b, a_id, _) = pair_with_files(&da, &db).await;
    let mut at_a = a.subscribe();
    let big = noise(200_000_000);
    let file = file_with(&db, "vídeo.mp4", &big);
    let sender = b.clone();
    let sending = tokio::spawn(async move { sender.send_file(a_id, "vídeo.mp4", file).await });

    let mut reached = 0;
    for _ in 0..2 {
        next_transfer(&mut at_a, |t| t.transferred > reached).await;
        b.session_manager().close_session(a_id, 0, "teste").await;
        let waiting = next_transfer(&mut at_a, |t| t.state != TransferState::Active).await;
        assert_eq!(waiting.state, TransferState::Waiting, "terminou antes da queda");
        let resumed = next_transfer(&mut at_a, |t| t.state == TransferState::Active).await;
        assert_eq!(resumed.transferred, waiting.transferred, "não continuou de onde parou");
        assert!(waiting.transferred > reached);
        reached = waiting.transferred;
    }
    timeout(WAIT * 3, sending).await.unwrap().unwrap().unwrap();
    assert_eq!(received(&da), ["vídeo.mp4"]);
    assert!(std::fs::read(da.path().join("recebidos/vídeo.mp4")).unwrap() == big, "conteúdo diferente");
}

#[tokio::test(flavor = "multi_thread")]
async fn gives_up_when_the_connection_does_not_return() {
    let (da, db) = (TempDir::new().unwrap(), TempDir::new().unwrap());
    let window = Duration::from_secs(2);
    let (a, b, a_id, _) = pair_files_between(
        start(SynoConfig { resume_window: window, ..config("a", &da) }).await,
        start(SynoConfig { resume_window: window, ..config("b", &db) }).await,
    ).await;
    let mut at_a = a.subscribe();
    let (sending, ..) = interrupted_send(&a, &b, a_id, &db).await;
    assert_failed(timeout(WAIT, sending).await.unwrap().unwrap(), FileError::Disconnected);
    next_transfer(&mut at_a, |t| t.state == TransferState::Failed(FileError::Disconnected)).await;
    assert!(received(&da).is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn cancelling_while_waiting_is_final() {
    // Quem recebe desiste: quem envia fica sabendo quando a conexão volta.
    let (da, db) = (TempDir::new().unwrap(), TempDir::new().unwrap());
    let (a, b, a_id, _) = pair_with_files(&da, &db).await;
    let mut at_a = a.subscribe();
    let (sending, at_receiver, _) = interrupted_send(&a, &b, a_id, &db).await;
    a.cancel_transfer(at_receiver.id);
    next_transfer(&mut at_a, |t| t.state == TransferState::Failed(FileError::Cancelled)).await;
    come_back(&a, &b).await;
    assert_failed(timeout(WAIT * 3, sending).await.unwrap().unwrap(), FileError::Cancelled);
    assert!(received(&da).is_empty());

    // Quem envia desiste.
    let (sending, _, at_sender) = interrupted_send(&a, &b, a_id, &db).await;
    b.cancel_transfer(at_sender.id);
    assert_failed(timeout(WAIT, sending).await.unwrap().unwrap(), FileError::Cancelled);
}

#[tokio::test(flavor = "multi_thread")]
async fn file_changed_while_waiting_is_not_mixed() {
    let (da, db) = (TempDir::new().unwrap(), TempDir::new().unwrap());
    let (a, b, a_id, _) = pair_with_files(&da, &db).await;
    let (sending, ..) = interrupted_send(&a, &b, a_id, &db).await;
    std::fs::File::options().write(true).open(db.path().join("enorme")).unwrap().set_len(20_000_000_001).unwrap();
    let mut at_a = a.subscribe();
    come_back(&a, &b).await;
    assert_failed(timeout(WAIT * 3, sending).await.unwrap().unwrap(), FileError::Changed);
    next_transfer(&mut at_a, |t| t.state == TransferState::Failed(FileError::Changed)).await;
    assert!(received(&da).is_empty());
}

/// Precisa de uma rede com multicast.
#[tokio::test(flavor = "multi_thread")]
async fn finds_device_by_mdns() {
    let (da, db) = (TempDir::new().unwrap(), TempDir::new().unwrap());
    let (a, b) = (device_with("a", &da, true).await, device_with("b", &db, true).await);
    let offer = a.start_pairing().await.unwrap();
    assert_eq!(b.pair_by_code(offer.code).await.unwrap().name, "a");
}

#[cfg(unix)]
#[tokio::test]
async fn private_key_file_is_owner_only() {
    use std::os::unix::fs::PermissionsExt;
    let dir = TempDir::new().unwrap();
    let _a = device("a", &dir).await;
    let mode = std::fs::metadata(dir.path().join("syno.redb")).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
}

async fn next_message(events: &mut Receiver<CoreEvent>) -> Message {
    timeout(WAIT, async {
        loop {
            if let CoreEvent::Message { message, .. } = events.recv().await.unwrap() {
                return *message;
            }
        }
    })
    .await
    .expect("mensagem não chegou")
}

#[tokio::test(flavor = "multi_thread")]
async fn notifications_are_mirrored_answered_and_dismissed() {
    let (dp, dc) = (TempDir::new().unwrap(), TempDir::new().unwrap());
    let (phone, pc) = (device("phone", &dp).await, device("pc", &dc).await);
    let phone_id = pair(&phone, &pc).await.id;
    let pc_id = pc.identity().get_identity().await.unwrap().id;
    let (mut on_phone, mut on_pc) = (phone.subscribe(), pc.subscribe());

    // Vem desligado, e ligar só no PC não basta.
    assert!(pc.send_message(phone_id, Message::NotificationsRequest).await.is_err());
    pc.toggle_feature(phone_id, Capability::Notifications, true).await.unwrap();
    let e = pc.deliver(phone_id, Message::NotificationsRequest, WAIT).await.unwrap_err();
    assert!(matches!(e, SynoError::PermissionDenied(_)), "{e}");
    phone.toggle_feature(pc_id, Capability::Notifications, true).await.unwrap();

    let item = Notification {
        id: "0|chat|1".into(),
        package: "chat".into(),
        app: "Chat".into(),
        title: "Ana".into(),
        text: "chegou?".into(),
        icon: Some(vec![137, 80, 78, 71]),
        actions: vec![NotificationAction { id: "0|Responder".into(), title: "Responder".into(), reply: true }],
        timestamp: chrono::Utc::now(),
        dismissible: true,
        alert: true,
    };
    pc.deliver(phone_id, Message::NotificationsRequest, WAIT).await.unwrap();
    assert!(matches!(next_message(&mut on_phone).await, Message::NotificationsRequest));
    phone.broadcast(Message::NotificationList { granted: true, items: vec![item.clone()] }).await;
    match next_message(&mut on_pc).await {
        Message::NotificationList { granted: true, items } => assert_eq!(items, vec![item.clone()]),
        other => panic!("{other:?}"),
    }

    let act = |reply: Option<&str>| Message::NotificationAction {
        id: item.id.clone(), action_id: "0|Responder".into(), reply: reply.map(Into::into),
    };
    pc.deliver(phone_id, act(Some("sim")), WAIT).await.unwrap();
    assert!(matches!(next_message(&mut on_phone).await, Message::NotificationAction { reply: Some(r), .. } if r == "sim"));
    pc.deliver(phone_id, Message::NotificationRemoved { id: item.id.clone() }, WAIT).await.unwrap();
    assert!(matches!(next_message(&mut on_phone).await, Message::NotificationRemoved { id } if id == item.id));

    // Cada parte se desliga sozinha; desligar as notificações desliga tudo.
    phone.toggle_feature(pc_id, Capability::NotificationReply, false).await.unwrap();
    assert!(pc.deliver(phone_id, act(Some("de novo")), WAIT).await.is_err());
    pc.deliver(phone_id, act(None), WAIT).await.unwrap();
    phone.toggle_feature(pc_id, Capability::Notifications, false).await.unwrap();
    assert!(pc.deliver(phone_id, act(None), WAIT).await.is_err());
}

#[tokio::test(flavor = "multi_thread")]
async fn media_is_shown_and_controlled_only_while_enabled() {
    let (dp, dc) = (TempDir::new().unwrap(), TempDir::new().unwrap());
    let (phone, pc) = (device("phone", &dp).await, device("pc", &dc).await);
    let phone_id = pair(&phone, &pc).await.id;
    let pc_id = pc.identity().get_identity().await.unwrap().id;
    let (mut on_phone, mut on_pc) = (phone.subscribe(), pc.subscribe());

    assert!(pc.send_message(phone_id, Message::MediaRequest).await.is_err());
    pc.toggle_feature(phone_id, Capability::MediaControls, true).await.unwrap();
    phone.toggle_feature(pc_id, Capability::MediaControls, true).await.unwrap();

    let media = Media {
        app: "Akoue".into(),
        title: "Faixa".into(),
        artist: "Banda".into(),
        album: "Disco".into(),
        artwork_id: Some(-7),
        artwork: Some(vec![0xff, 0xd8]),
        playing: true,
        position: 61_000,
        duration: Some(180_000),
        speed: 1.0,
        volume: Some(40),
        can_next: true,
        can_previous: false,
        can_seek: true,
    };
    phone.broadcast(Message::MediaState { granted: true, media: Some(media.clone()) }).await;
    match next_message(&mut on_pc).await {
        Message::MediaState { granted: true, media: got } => assert_eq!(got, Some(media)),
        other => panic!("{other:?}"),
    }
    for command in [MediaCommand::Pause, MediaCommand::Seek(90_000), MediaCommand::Volume(55)] {
        pc.deliver(phone_id, Message::MediaCommand(command), WAIT).await.unwrap();
        assert!(matches!(next_message(&mut on_phone).await, Message::MediaCommand(c) if c == command));
    }

    phone.toggle_feature(pc_id, Capability::MediaControls, false).await.unwrap();
    assert!(pc.deliver(phone_id, Message::MediaCommand(MediaCommand::Play), WAIT).await.is_err());
}

#[tokio::test(flavor = "multi_thread")]
async fn phone_is_found_and_controlled_only_with_its_own_feature() {
    let (dp, dc) = (TempDir::new().unwrap(), TempDir::new().unwrap());
    let (phone, pc) = (device("phone", &dp).await, device("pc", &dc).await);
    let phone_id = pair(&phone, &pc).await.id;
    let pc_id = pc.identity().get_identity().await.unwrap().id;
    let (mut on_phone, mut on_pc) = (phone.subscribe(), pc.subscribe());

    for core in [(&pc, phone_id), (&phone, pc_id)] {
        core.0.toggle_feature(core.1, Capability::FindDevice, true).await.unwrap();
    }
    pc.deliver(phone_id, Message::FindDeviceRing, WAIT).await.unwrap();
    assert!(matches!(next_message(&mut on_phone).await, Message::FindDeviceRing));
    phone.broadcast(Message::FindDeviceState { ringing: true }).await;
    assert!(matches!(next_message(&mut on_pc).await, Message::FindDeviceState { ringing: true }));

    // Achar o telefone não dá direito a mexer nele.
    let torch = Message::PhoneControlSet(PhoneControl::Torch(true));
    assert!(pc.send_message(phone_id, torch.clone()).await.is_err());
    pc.toggle_feature(phone_id, Capability::PhoneControls, true).await.unwrap();
    assert!(pc.deliver(phone_id, torch.clone(), WAIT).await.is_err());
    phone.toggle_feature(pc_id, Capability::PhoneControls, true).await.unwrap();
    pc.deliver(phone_id, torch, WAIT).await.unwrap();
    assert!(matches!(next_message(&mut on_phone).await, Message::PhoneControlSet(PhoneControl::Torch(true))));
}

#[tokio::test(flavor = "multi_thread")]
async fn timeline_survives_restart_and_forgets_removed_devices() {
    let (da, db) = (TempDir::new().unwrap(), TempDir::new().unwrap());
    let a = device("a", &da).await;
    let b = device("b", &db).await;
    let b_id = pair(&b, &a).await.id;
    let sent = Activity::FileSent { name: "foto.jpg".into() };
    a.record(b_id, sent.clone()).await.unwrap();
    a.record(uuid::Uuid::new_v4(), Activity::TextSent).await.unwrap();
    a.stop().await.unwrap();
    drop(a);

    // As tarefas em segundo plano soltam o banco logo após o encerramento.
    tokio::time::sleep(Duration::from_secs(1)).await;
    let a = device("a", &da).await;
    let entries = a.timeline().await;
    assert_eq!(entries.len(), 1, "só dispositivos pareados entram");
    assert_eq!((entries[0].device_id, &entries[0].activity), (b_id, &sent));

    a.remove_device(b_id).await.unwrap();
    a.record(b_id, Activity::Disconnected).await.unwrap();
    assert!(a.timeline().await.is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn phone_folders_are_browsed_downloaded_and_filled() {
    let (dphone, dpc, storage) = (TempDir::new().unwrap(), TempDir::new().unwrap(), TempDir::new().unwrap());
    let (phone, pc) = (device("phone", &dphone).await, device("pc", &dpc).await);
    let phone_id = pair(&phone, &pc).await.id;
    let pc_id = phone.get_paired_devices().await.unwrap()[0].id;
    let photo = noise(3_000_000);
    std::fs::create_dir(storage.path().join("DCIM")).unwrap();
    std::fs::write(storage.path().join("DCIM/foto 1.jpg"), &photo).unwrap();

    // Desligado no PC, nem sai; desligado no telefone, o telefone recusa.
    assert!(matches!(pc.list_files(phone_id, "").await, Err(SynoError::PermissionDenied(_))));
    pc.toggle_feature(phone_id, Capability::FileManager, true).await.unwrap();
    assert!(matches!(pc.list_files(phone_id, "").await, Err(SynoError::PermissionDenied(_))));
    assert!(matches!(pc.download_file(phone_id, "DCIM/foto 1.jpg").await, Err(SynoError::PermissionDenied(_))));
    phone.toggle_feature(pc_id, Capability::FileManager, true).await.unwrap();
    assert!(matches!(pc.list_files(phone_id, "").await, Err(SynoError::FileAccess(FileAccessError::NoAccess))));
    phone.set_shared_root(Some(storage.path().into()));

    let root = pc.list_files(phone_id, "").await.unwrap();
    assert!(root.entries.len() == 1 && root.entries[0].is_dir && root.entries[0].name == "DCIM");
    let dcim = pc.list_files(phone_id, "DCIM").await.unwrap();
    assert_eq!((dcim.entries[0].name.as_str(), dcim.entries[0].size), ("foto 1.jpg", photo.len() as u64));

    // O envio comum de arquivos está desligado nos dois: baixar não depende dele.
    let path = pc.download_file(phone_id, "DCIM/foto 1.jpg").await.unwrap();
    assert!(path.starts_with(dpc.path()) && std::fs::read(path).unwrap() == photo);
    for (path, error) in [("DCIM/outra.jpg", FileAccessError::NotFound), ("../x", FileAccessError::Denied)] {
        let e = pc.download_file(phone_id, path).await.unwrap_err();
        assert!(matches!(e, SynoError::FileAccess(e) if e == error), "{e}");
    }

    let upload = |name: &'static str, folder: &'static str| {
        let (pc, file) = (pc.clone(), file_with(&dpc, "origem", b"nova"));
        async move { pc.send_file_to(phone_id, folder, name, file).await }
    };
    upload("foto 1.jpg", "DCIM").await.unwrap();
    assert_eq!(std::fs::read(storage.path().join("DCIM/foto 1 (1).jpg")).unwrap(), b"nova");
    assert!(std::fs::read(storage.path().join("DCIM/foto 1.jpg")).unwrap() == photo, "o original não muda");
    for folder in ["..", "nada"] {
        assert!(matches!(upload("a", folder).await, Err(SynoError::File(FileError::Storage))));
    }
    assert!(received(&dphone).is_empty());

    assert!(dcim.can_create);
    pc.create_folder(phone_id, "DCIM", "Viagem").await.unwrap();
    assert!(storage.path().join("DCIM/Viagem").is_dir());
    let e = pc.create_folder(phone_id, "DCIM", "Viagem").await.unwrap_err();
    assert!(matches!(e, SynoError::FileAccess(FileAccessError::Exists)), "{e}");

    // O telefone não vê o PC nem manda o que não foi pedido.
    assert!(matches!(phone.create_folder(pc_id, "", "a").await, Err(SynoError::FileAccess(FileAccessError::NoAccess))));
    assert!(matches!(phone.list_files(pc_id, "").await, Err(SynoError::FileAccess(FileAccessError::NoAccess))));
    let e = phone.send_file(pc_id, "a", file_with(&dphone, "a", b"x")).await.unwrap_err();
    assert!(matches!(e, SynoError::PermissionDenied(_)), "{e}");
}

#[tokio::test(flavor = "multi_thread")]
async fn interrupted_download_continues() {
    let (dphone, dpc, storage) = (TempDir::new().unwrap(), TempDir::new().unwrap(), TempDir::new().unwrap());
    let (phone, pc) = (device("phone", &dphone).await, device("pc", &dpc).await);
    let phone_id = pair(&phone, &pc).await.id;
    let pc_id = phone.get_paired_devices().await.unwrap()[0].id;
    pc.toggle_feature(phone_id, Capability::FileManager, true).await.unwrap();
    phone.toggle_feature(pc_id, Capability::FileManager, true).await.unwrap();
    phone.set_shared_root(Some(storage.path().into()));
    let video = noise(150_000_000);
    std::fs::write(storage.path().join("v.mp4"), &video).unwrap();

    let mut events = pc.subscribe();
    let downloading = tokio::spawn({
        let pc = pc.clone();
        async move { pc.download_file(phone_id, "v.mp4").await }
    });
    next_transfer(&mut events, |t| t.transferred > 0).await;
    pc.session_manager().close_session(phone_id, 0, "queda").await;
    next_transfer(&mut events, |t| t.state == TransferState::Waiting).await;
    let path = timeout(WAIT * 3, downloading).await.unwrap().unwrap().unwrap();
    assert!(std::fs::read(path).unwrap() == video);
}

#[tokio::test(flavor = "multi_thread")]
async fn apps_are_listed_only_while_enabled() {
    let (dphone, dpc) = (TempDir::new().unwrap(), TempDir::new().unwrap());
    let (phone, pc) = (device("phone", &dphone).await, device("pc", &dpc).await);
    let phone_id = pair(&phone, &pc).await.id;
    let pc_id = phone.get_paired_devices().await.unwrap()[0].id;
    pc.toggle_feature(phone_id, Capability::PhoneApps, true).await.unwrap();
    assert!(matches!(pc.list_apps(phone_id).await, Err(SynoError::PermissionDenied(_))));

    phone.toggle_feature(pc_id, Capability::PhoneApps, true).await.unwrap();
    let mut at_phone = phone.subscribe();
    // Bem mais ícones do que um telefone cheio de apps.
    let icon = vec![200u8; 30_000];
    let answer = async {
        while !matches!(next_message(&mut at_phone).await, Message::AppListRequest) {}
        let apps = (0..230).map(|i| AppInfo {
            package_name: format!("app.{i}"),
            name: "App".into(),
            icon: Some(icon.clone()),
            version: "1".into(),
            updated: chrono::Utc::now(),
            installed: None,
        }).collect();
        phone.broadcast(Message::AppListResponse { apps }).await;
    };
    let (apps, ()) = tokio::join!(pc.list_apps(phone_id), answer);
    let apps = apps.unwrap();
    assert_eq!((apps.len(), apps[229].icon.as_ref()), (230, Some(&icon)));
}

#[tokio::test(flavor = "multi_thread")]
async fn copied_images_and_thumbnails_need_both_sides() {
    let (dphone, dpc, storage) = (TempDir::new().unwrap(), TempDir::new().unwrap(), TempDir::new().unwrap());
    let (phone, pc) = (device("phone", &dphone).await, device("pc", &dpc).await);
    let phone_id = pair(&phone, &pc).await.id;
    let pc_id = phone.get_paired_devices().await.unwrap()[0].id;
    // Do maior tamanho aceito, para provar que cabe em uma mensagem.
    let picture = noise(syno_protocol::MAX_IMAGE_SIZE as u32);
    let image = || Message::ClipboardImage { data: picture.clone(), mime: "image/png".into(), timestamp: chrono::Utc::now() };

    assert!(matches!(pc.deliver(phone_id, image(), WAIT).await, Err(SynoError::PermissionDenied(_))));
    for capability in [Capability::ClipboardImage, Capability::FileManager] {
        pc.toggle_feature(phone_id, capability, true).await.unwrap();
    }
    assert!(matches!(pc.deliver(phone_id, image(), WAIT).await, Err(SynoError::PermissionDenied(_))));
    assert!(matches!(pc.thumbnail(phone_id, "a.jpg").await, Err(SynoError::PermissionDenied(_))));

    for capability in [Capability::ClipboardImage, Capability::FileManager] {
        phone.toggle_feature(pc_id, capability, true).await.unwrap();
    }
    let mut at_phone = phone.subscribe();
    pc.deliver(phone_id, image(), WAIT).await.unwrap();
    assert!(matches!(next_message(&mut at_phone).await, Message::ClipboardImage { data, .. } if data == picture));

    std::fs::write(storage.path().join("a.jpg"), b"foto").unwrap();
    phone.set_shared_root(Some(storage.path().into()));
    assert!(phone.shared_file("a.jpg").is_some());
    assert!(phone.shared_file("../a.jpg").is_none() && phone.shared_file("").is_none());
    for expected in [Some(vec![200u8; 20_000]), None] {
        let answer = async {
            let Message::FileThumbnailRequest { id, path } = next_message(&mut at_phone).await else { panic!("outro pedido") };
            assert_eq!(path, "a.jpg");
            phone.send_message(pc_id, Message::FileThumbnailResponse { id, data: expected.clone() }).await.unwrap();
        };
        let (thumbnail, ()) = tokio::join!(pc.thumbnail(phone_id, "a.jpg"), answer);
        assert_eq!(thumbnail.unwrap(), expected);
    }
}

/// Espera a prateleira ficar como pedido.
async fn shelf_until(core: &SynoCore, done: impl Fn(&[syno_core::ShelfEntry]) -> bool) -> Vec<syno_core::ShelfEntry> {
    timeout(WAIT, async {
        loop {
            let entries = core.shelf().await;
            if done(&entries) {
                return entries;
            }
            tokio::time::sleep(std::time::Duration::from_millis(30)).await;
        }
    }).await.expect("a prateleira não ficou como esperado")
}

#[tokio::test(flavor = "multi_thread")]
async fn shelf_is_the_same_on_both_devices() {
    let (dphone, dpc) = (TempDir::new().unwrap(), TempDir::new().unwrap());
    let (phone, pc) = (device("phone", &dphone).await, device("pc", &dpc).await);
    let phone_id = pair(&phone, &pc).await.id;
    let pc_id = phone.get_paired_devices().await.unwrap()[0].id;
    let photo = noise(3_000_000);

    // Deixados com o recurso desligado: ficam só onde estão.
    pc.shelve_text("do pc".into()).await.unwrap();
    phone.shelve_file("foto.jpg", file_with(&dphone, "origem", &photo)).await.unwrap();
    pc.toggle_feature(phone_id, Capability::Shelf, true).await.unwrap();
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    assert_eq!((pc.shelf().await.len(), phone.shelf().await.len()), (1, 1));

    // Ligar no segundo junta as duas; o arquivo vem sozinho, sem virar transferência.
    let mut events = pc.subscribe();
    phone.toggle_feature(pc_id, Capability::Shelf, true).await.unwrap();
    let at_pc = shelf_until(&pc, |s| s.len() == 2 && s.iter().any(|e| e.path.is_some())).await;
    assert_eq!(shelf_until(&phone, |s| s.len() == 2).await.len(), 2);
    let file = at_pc.iter().find(|e| e.path.is_some()).unwrap();
    assert!(file.item.from == "phone" && std::fs::read(file.path.as_ref().unwrap()).unwrap() == photo);
    while let Ok(event) = events.try_recv() {
        assert!(!matches!(event, CoreEvent::Transfer(_)));
    }
    assert!(received(&dpc).is_empty());

    let saved = pc.save_from_shelf(file.item.id).await.unwrap();
    assert!(saved.ends_with("recebidos/foto.jpg") && std::fs::read(saved).unwrap() == photo);

    // Tirar em um tira do outro, com o arquivo junto.
    let path = file.path.clone().unwrap();
    phone.unshelve(file.item.id).await.unwrap();
    shelf_until(&pc, |s| s.len() == 1).await;
    assert!(!path.exists());

    // O que mudou longe um do outro se acerta na volta, inclusive depois de reabrir.
    pc.stop().await.unwrap();
    phone.unshelve(phone.shelf().await[0].item.id).await.unwrap();
    phone.shelve_text("de longe".into()).await.unwrap();
    assert!(phone.shelve_text("  ".into()).await.is_err());
    pc.start().await.unwrap();
    phone.stop().await.unwrap();
    phone.start().await.unwrap();
    let addr = phone.transport().local_addr().await.unwrap();
    pc.transport().remember_addr(addr).await.unwrap();
    pc.connect_device(phone_id).await.unwrap();
    let back = shelf_until(&pc, |s| s.len() == 1 && s[0].item.from == "phone").await;
    assert!(matches!(&back[0].item.content, syno_protocol::ShelfContent::Text { text } if text == "de longe"));
}

/// Caminho e conteúdo de tudo o que há na pasta, fora o que é do syno.
fn tree(root: &std::path::Path) -> std::collections::BTreeMap<String, String> {
    fn walk(root: &std::path::Path, dir: &std::path::Path, found: &mut std::collections::BTreeMap<String, String>) {
        for entry in std::fs::read_dir(dir).unwrap().map(|e| e.unwrap()) {
            let path = entry.path();
            if path.is_dir() {
                walk(root, &path, found);
            } else {
                found.insert(path.strip_prefix(root).unwrap().to_str().unwrap().into(), String::from_utf8_lossy(&std::fs::read(&path).unwrap()).into());
            }
        }
    }
    let mut found = Default::default();
    walk(root, root, &mut found);
    found.retain(|path, _| !path.starts_with(".syno/"));
    found
}

/// O que está na lixeira, sem a data da rodada.
fn trashed(root: &std::path::Path) -> Vec<(String, String)> {
    let rounds = std::fs::read_dir(root.join(".syno/lixeira")).into_iter().flatten();
    let mut all: Vec<_> = rounds.flat_map(|round| tree(&round.unwrap().path())).collect();
    all.sort();
    all
}

fn files(expected: &[(&str, &str)]) -> std::collections::BTreeMap<String, String> {
    expected.iter().map(|(path, content)| (path.to_string(), content.to_string())).collect()
}

struct Synced {
    phone: Arc<SynoCore>,
    pc: Arc<SynoCore>,
    phone_id: uuid::Uuid,
    pc_id: uuid::Uuid,
    /// `Backup` no telefone e a pasta do PC.
    there: std::path::PathBuf,
    here: std::path::PathBuf,
    id: uuid::Uuid,
    _dirs: [TempDir; 4],
}

impl Synced {
    async fn new() -> Self {
        let dirs = [(); 4].map(|_| TempDir::new().unwrap());
        let (phone, pc) = (device("phone", &dirs[0]).await, device("pc", &dirs[1]).await);
        let phone_id = pair(&phone, &pc).await.id;
        let pc_id = phone.get_paired_devices().await.unwrap()[0].id;
        pc.toggle_feature(phone_id, Capability::FileManager, true).await.unwrap();
        phone.toggle_feature(pc_id, Capability::FileManager, true).await.unwrap();
        phone.set_shared_root(Some(dirs[2].path().into()));
        let there = dirs[2].path().join("Backup");
        std::fs::create_dir(&there).unwrap();
        let here = dirs[3].path().to_path_buf();
        let id = pc.add_synced_folder(phone_id, "Backup", &here).await.unwrap().id;
        Self { phone, pc, phone_id, pc_id, there, here, id, _dirs: dirs }
    }

    fn write(&self, path: &str, content: &str) {
        let path = self.there.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, content).unwrap();
    }

    async fn sync(&self) -> syno_core::SyncedFolder {
        let _ = timeout(WAIT * 2, self.pc.sync_folder(self.id)).await.expect("a rodada não terminou");
        self.pc.synced_folders().await.unwrap().remove(0)
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn synced_folder_follows_the_phone_and_loses_nothing() {
    let s = Synced::new().await;
    for (path, content) in [("a.txt", "a1"), ("sub/fundo/b.txt", "b1"), ("sub/c.txt", "c1"), ("vazio.txt", ""), (".trashed-1-x", "x"), (".stfolder/m", "x")] {
        s.write(path, content);
    }
    let (mut transfers, mut there_transfers) = (s.pc.subscribe(), s.phone.subscribe());
    let done = s.sync().await;
    assert!(done.problem.is_none() && done.last_sync.is_some() && done.files == 4 && done.progress.is_none(), "{done:?}");
    assert_eq!(tree(&s.here), files(&[("a.txt", "a1"), ("sub/fundo/b.txt", "b1"), ("sub/c.txt", "c1"), ("vazio.txt", "")]));
    let time = |p: std::path::PathBuf| std::fs::metadata(p).unwrap().modified().unwrap();
    assert_eq!(time(s.here.join("a.txt")), time(s.there.join("a.txt")));
    for events in [&mut transfers, &mut there_transfers] {
        while let Ok(event) = events.try_recv() {
            assert!(!matches!(event, CoreEvent::Transfer(_)), "a sincronização não enche a lista de transferências");
        }
    }

    // Mudou, sumiu, e mudou dos dois lados.
    s.write("a.txt", "a2 maior");
    s.write("sub/c.txt", "c2 maior");
    std::fs::write(s.here.join("sub/c.txt"), "daqui").unwrap();
    std::fs::remove_dir_all(s.there.join("sub/fundo")).unwrap();
    std::fs::write(s.here.join("só aqui.txt"), "meu").unwrap();
    assert!(s.sync().await.problem.is_none());
    let expected = files(&[("a.txt", "a2 maior"), ("sub/c.txt", "c2 maior"), ("sub/c (versão do PC).txt", "daqui"), ("vazio.txt", ""), ("só aqui.txt", "meu")]);
    assert_eq!(tree(&s.here), expected);
    assert!(!s.here.join("sub/fundo").exists());
    assert_eq!(trashed(&s.here), [("a.txt".into(), "a1".into()), ("sub/fundo/b.txt".into(), "b1".into())]);

    // Sem nada novo, nada muda. O que se apaga aqui volta; o que se edita aqui e some lá, fica.
    s.sync().await;
    assert_eq!(tree(&s.here), expected);
    std::fs::remove_file(s.here.join("vazio.txt")).unwrap();
    std::fs::write(s.here.join("a.txt"), "editado").unwrap();
    std::fs::remove_file(s.there.join("a.txt")).unwrap();
    s.sync().await;
    assert_eq!(tree(&s.here)["a.txt"], "editado");
    assert!(s.here.join("vazio.txt").exists());
    assert_eq!(trashed(&s.here).len(), 2);

    // Arquivo que vira pasta.
    std::fs::remove_file(s.there.join("vazio.txt")).unwrap();
    s.write("vazio.txt/dentro", "d");
    assert!(s.sync().await.problem.is_none());
    assert_eq!(tree(&s.here)["vazio.txt/dentro"], "d");

    s.pc.remove_synced_folder(s.id).await.unwrap();
    assert!(s.pc.synced_folders().await.unwrap().is_empty() && s.here.join("a.txt").exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn synced_folder_is_untouched_when_something_looks_wrong() {
    let s = Synced::new().await;
    s.write("a.txt", "a");
    s.write("fechada/b.txt", "b");
    s.sync().await;
    let expected = tree(&s.here);

    // Uma subpasta ilegível: o que falta pode só não ter sido visto.
    use std::os::unix::fs::PermissionsExt;
    let closed = s.there.join("fechada");
    std::fs::set_permissions(&closed, std::fs::Permissions::from_mode(0o000)).unwrap();
    std::fs::remove_file(s.there.join("a.txt")).unwrap();
    if std::fs::read_dir(&closed).is_err() {
        assert!(s.sync().await.problem.is_some_and(|p| p.contains("fechada")));
        assert_eq!(tree(&s.here), expected);
    }
    std::fs::set_permissions(&closed, std::fs::Permissions::from_mode(0o755)).unwrap();

    std::fs::remove_dir_all(&closed).unwrap();
    assert!(s.sync().await.problem.is_some_and(|p| p.contains("vazia")));
    std::fs::remove_dir(&s.there).unwrap();
    assert!(s.sync().await.problem.is_some_and(|p| p.contains("não existe mais")));
    s.write("a.txt", "a");
    s.phone.toggle_feature(s.pc_id, Capability::FileManager, false).await.unwrap();
    assert!(s.sync().await.problem.is_some());
    s.phone.toggle_feature(s.pc_id, Capability::FileManager, true).await.unwrap();
    assert_eq!(tree(&s.here), expected);

    // O disco do PC não está montado: nada é gravado no lugar dele.
    let away = s.here.with_extension("fora");
    std::fs::rename(&s.here, &away).unwrap();
    std::fs::create_dir(&s.here).unwrap();
    assert!(s.sync().await.problem.is_some_and(|p| p.contains("montado")));
    assert!(tree(&s.here).is_empty());
    std::fs::remove_dir(&s.here).unwrap();
    std::fs::rename(&away, &s.here).unwrap();
    assert!(s.sync().await.problem.is_none());
    assert_eq!(tree(&s.here), files(&[("a.txt", "a")]));

    // Uma pasta não recebe de dois lugares.
    std::fs::create_dir(s.here.join("sub")).unwrap();
    for local in [s.here.clone(), s.here.join("sub"), s.here.parent().unwrap().into()] {
        assert!(s.pc.add_synced_folder(s.phone_id, "Outra", &local).await.is_err());
    }
    s.pc.remove_device(s.phone_id).await.unwrap();
    assert!(s.pc.synced_folders().await.unwrap().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn synced_folder_adopts_what_is_already_here() {
    let s = Synced::new().await;
    s.write("igual.txt", "mesmo");
    s.write("outro.txt", "do telefone");
    let modified = std::fs::metadata(s.there.join("igual.txt")).unwrap().modified().unwrap();
    // Mesmo tamanho e data: é o mesmo arquivo. O conteúdo diferente mostra se ele foi trocado.
    std::fs::write(s.here.join("igual.txt"), "MESMO").unwrap();
    std::fs::File::options().write(true).open(s.here.join("igual.txt")).unwrap().set_modified(modified).unwrap();
    std::fs::write(s.here.join("outro.txt"), "do pc").unwrap();
    assert_eq!(s.sync().await.files, 2);
    assert_eq!(tree(&s.here), files(&[("igual.txt", "MESMO"), ("outro.txt", "do telefone"), ("outro (versão do PC).txt", "do pc")]));
    assert!(trashed(&s.here).is_empty());
}

/// Um PC e um telefone que mostra `storage`.
async fn pc_and_phone(dirs: &[TempDir; 3]) -> (Arc<SynoCore>, Arc<SynoCore>, uuid::Uuid) {
    let (pc, phone) = (device("pc", &dirs[0]).await, device("phone", &dirs[1]).await);
    let phone_id = pair(&phone, &pc).await.id;
    let pc_id = phone.get_paired_devices().await.unwrap()[0].id;
    pc.toggle_feature(phone_id, Capability::FileManager, true).await.unwrap();
    phone.toggle_feature(pc_id, Capability::FileManager, true).await.unwrap();
    phone.set_shared_root(Some(dirs[2].path().into()));
    std::fs::create_dir(dirs[2].path().join("Musica")).unwrap();
    (pc, phone, phone_id)
}

#[tokio::test(flavor = "multi_thread")]
async fn whole_folder_is_sent_once_and_in_place() {
    let dirs = [(); 3].map(|()| TempDir::new().unwrap());
    let (pc, _phone, phone_id) = pc_and_phone(&dirs).await;
    let source = TempDir::new().unwrap();
    let albums = source.path().join("Coleção");
    std::fs::create_dir_all(albums.join("vazia")).unwrap();
    for album in 0..50 {
        let dir = albums.join(format!("Artista {album}/Disco: {album}?"));
        std::fs::create_dir_all(&dir).unwrap();
        for song in 0..24 {
            std::fs::write(dir.join(format!("{song:02} - canção.mp3")), format!("{album}-{song}")).unwrap();
        }
    }
    #[cfg(unix)]
    std::os::unix::fs::symlink(&albums, albums.join("volta")).unwrap();

    let mut events = pc.subscribe();
    let watching = tokio::spawn(async move {
        let mut ids = std::collections::HashSet::new();
        loop {
            match events.recv().await {
                Ok(CoreEvent::Transfer(t)) => {
                    ids.insert(t.id);
                    assert!(t.transferred <= t.size, "{t:?}");
                    if matches!(t.state, TransferState::Done { .. }) {
                        return (ids.len(), t.name);
                    }
                }
                Ok(_) | Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {}
                Err(e) => panic!("{e}"),
            }
        }
    });
    let sent = pc.send_folder(phone_id, "Musica", albums.clone()).await.unwrap();
    assert_eq!(sent, FolderSent { name: "Coleção".into(), sent: 1200, skipped: 0, failed: vec![] });
    assert_eq!(watching.await.unwrap(), (1, "Coleção".into()), "uma linha só no andamento");
    let there = dirs[2].path().join("Musica/Coleção");
    let copied = tree(&there);
    assert_eq!(copied.len(), 1200);
    assert_eq!(copied["Artista 7/Disco_ 7_/03 - canção.mp3"], "7-3");
    assert!(there.join("vazia").is_dir() && !there.join("volta").exists());

    // De novo: só vai o que falta, e nada é trocado nem repetido.
    std::fs::remove_file(there.join("Artista 7/Disco_ 7_/03 - canção.mp3")).unwrap();
    let again = pc.send_folder(phone_id, "Musica", albums).await.unwrap();
    assert_eq!((again.sent, again.skipped), (1, 1199));
    assert_eq!(tree(&there), copied);

    assert!(pc.send_folder(phone_id, "nada", source.path().into()).await.is_err());
}

#[tokio::test(flavor = "multi_thread")]
async fn folder_survives_a_drop_and_stops_when_cancelled() {
    let dirs = [(); 3].map(|()| TempDir::new().unwrap());
    let (pc, _phone, phone_id) = pc_and_phone(&dirs).await;
    let source = TempDir::new().unwrap();
    let videos = source.path().join("videos");
    std::fs::create_dir(&videos).unwrap();
    let content = noise(60_000_000);
    for n in 0..4 {
        std::fs::write(videos.join(format!("{n}.mp4")), &content).unwrap();
    }
    let send = || tokio::spawn({
        let (pc, videos) = (pc.clone(), videos.clone());
        async move { pc.send_folder(phone_id, "Musica", videos).await }
    });
    let there = dirs[2].path().join("Musica/videos");
    let complete = || std::fs::read_dir(&there).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect::<Vec<_>>();

    let mut events = pc.subscribe();
    let sending = send();
    let t = next_transfer(&mut events, |t| t.transferred > 70_000_000).await;
    pc.cancel_transfer(t.id);
    assert!(matches!(sending.await.unwrap(), Err(SynoError::File(FileError::Cancelled))));
    tokio::time::sleep(Duration::from_millis(500)).await;
    let kept = complete();
    assert!(!kept.is_empty() && kept.len() < 4 && kept.iter().all(|n| n.ends_with(".mp4")), "{kept:?}");

    let sending = send();
    next_transfer(&mut events, |t| t.state == TransferState::Active && t.transferred > 60_000_000 * kept.len() as u64 + 1_000_000).await;
    pc.session_manager().close_session(phone_id, 0, "queda").await;
    let sent = timeout(Duration::from_secs(40), sending).await.unwrap().unwrap().unwrap();
    assert_eq!((sent.sent, sent.skipped, sent.failed.len()), (4 - kept.len(), kept.len(), 0));
    assert_eq!(complete().len(), 4);
    assert!((0..4).all(|n| std::fs::read(there.join(format!("{n}.mp4"))).unwrap() == content));
}
