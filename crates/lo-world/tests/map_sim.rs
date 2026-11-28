//! The map skeleton: two sessions on one map, movement broadcast and visibility (migration step 4).

use lo_core::{Clock, PlayerId};
use lo_world::{MapCmd, MapRegistry, Pos, SessionMsg, ShipSnapshot};
use tokio::sync::mpsc::UnboundedSender;

fn ship(player: u64, x: f64) -> ShipSnapshot {
    ShipSnapshot {
        player: PlayerId(player),
        name: format!("pilot{player}"),
        map: 1,
        pos: Pos::new(x, 0.0),
        speed: 100.0,
        hp: 1000,
        shield: 1000,
        faction: 0,
    }
}

fn join(
    registry: &MapRegistry,
    player: u64,
    x: f64,
) -> tokio::sync::mpsc::UnboundedReceiver<SessionMsg> {
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
    let handle = registry.handle(1, Clock::fixed(0.0));
    let tx2: UnboundedSender<SessionMsg> = tx.clone();
    tokio::spawn(async move {
        handle
            .send(MapCmd::Join {
                ship: ship(player, x),
                out: tx2,
            })
            .await;
    });
    rx
}

async fn next_packet(rx: &mut tokio::sync::mpsc::UnboundedReceiver<SessionMsg>) -> Option<String> {
    let msg = tokio::time::timeout(std::time::Duration::from_secs(1), rx.recv())
        .await
        .ok()??;
    match msg {
        SessionMsg::Packets(p) => p.first().map(|p| p.class.to_string()),
        _ => None,
    }
}

#[tokio::test]
async fn two_players_see_each_other_and_moves_are_relayed() {
    let registry = MapRegistry::new();
    let mut a = join(&registry, 1, 0.0);
    let mut b = join(&registry, 2, 100.0);

    // Each one receives the other's ShipCreateCommand.
    assert_eq!(
        next_packet(&mut a).await.as_deref(),
        Some("ShipCreateCommand")
    );
    assert_eq!(
        next_packet(&mut b).await.as_deref(),
        Some("ShipCreateCommand")
    );

    // A moves; B, who sees A, receives the MoveCommand.
    registry
        .handle(1, Clock::fixed(0.0))
        .send(MapCmd::Move {
            player: PlayerId(1),
            to: Pos::new(500.0, 0.0),
        })
        .await;
    assert_eq!(next_packet(&mut b).await.as_deref(), Some("MoveCommand"));
    // A does not receive its own movement (the client already moved).
    assert!(
        tokio::time::timeout(std::time::Duration::from_millis(100), a.recv())
            .await
            .is_err()
    );
}

#[tokio::test]
async fn leaving_tells_the_others() {
    let registry = MapRegistry::new();
    let mut a = join(&registry, 1, 0.0);
    let mut b = join(&registry, 2, 10.0);
    assert_eq!(
        next_packet(&mut a).await.as_deref(),
        Some("ShipCreateCommand")
    );
    assert_eq!(
        next_packet(&mut b).await.as_deref(),
        Some("ShipCreateCommand")
    );

    registry
        .handle(1, Clock::fixed(0.0))
        .send(MapCmd::Leave {
            player: PlayerId(2),
        })
        .await;
    assert_eq!(
        next_packet(&mut a).await.as_deref(),
        Some("ShipRemoveCommand")
    );
}
