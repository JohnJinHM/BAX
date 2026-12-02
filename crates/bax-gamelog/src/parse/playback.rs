use super::{LogEvent, LogTime, MatchId, PlayerId, RoomKind, Team, TimedEvent, key_values};

#[derive(Debug)]
pub(super) enum RoomStream {
    Live,
    AwaitingRoster {
        id: MatchId,
        pending: Vec<TimedEvent>,
    },
    Playback(MatchId),
}

impl RoomStream {
    pub(super) fn enter(&mut self, room: RoomKind, id: MatchId, message: &str) {
        if let Some(fields) = message.strip_prefix("[NET_ROOM] Network lifecycle | ") {
            let mut endpoints = [None; 4];
            for (key, value) in key_values(fields) {
                match key {
                    "ServerIp" => endpoints[0] = Some(value),
                    "ServerPort" => endpoints[1] = Some(value),
                    "ConnectionIp" => endpoints[2] = Some(value),
                    "ConnectionPort" => endpoints[3] = Some(value),
                    _ => {}
                }
            }
            *self = if room == RoomKind::GameRoom
                && endpoints == [Some("unknown"), Some("0"), Some("unknown"), Some("0")]
            {
                Self::AwaitingRoster {
                    id,
                    pending: Vec::new(),
                }
            } else {
                Self::Live
            };
        } else {
            // 结构化进房行之后紧跟同场简写。它不代表第二次进房。
            let same = match self {
                Self::Live => true,
                Self::AwaitingRoster { id: old, .. } | Self::Playback(old) => *old == id,
            };
            if room == RoomKind::WaitingRoom || !same {
                *self = Self::Live;
            }
        }
    }

    pub(super) fn emit(&mut self, out: &mut Vec<TimedEvent>, at: LogTime, event: LogEvent) {
        let timed = TimedEvent { at, event };
        match self {
            Self::Live => out.push(timed),
            Self::Playback(_) => {}
            Self::AwaitingRoster { id, pending } => {
                if let LogEvent::PlayerList { players } = &timed.event {
                    if players.iter().any(|p| {
                        p.id == PlayerId(i32::MAX as u64)
                            && p.team == Team::Spectators
                            && p.name.as_deref() == Some("Replay Spectator")
                    }) {
                        *self = Self::Playback(*id);
                    } else {
                        out.append(pending);
                        out.push(timed);
                        *self = Self::Live;
                    }
                } else {
                    pending.push(timed);
                }
            }
        }
    }
}
