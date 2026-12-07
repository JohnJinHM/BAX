use super::Details;
use bax_core::PlayerId;
use quick_protobuf::{BytesReader, Error, Result};
use std::collections::HashMap;

#[derive(Debug, Default)]
pub(crate) struct UnitLifetimes(HashMap<i64, Option<UnitTrack>>);

#[derive(Debug)]
struct UnitTrack {
    unit_id: i64,
    owner: i64,
    spawn_ms: u32,
    removed_ms: Option<u32>,
    // D7 messages in stream order. Retain changes across removal (death / RTB).
    controllers: Vec<PlayerId>,
}

impl UnitLifetimes {
    fn track(&self, key: &str, expected_type: i64) -> Option<&UnitTrack> {
        self.0
            .get(&key.parse().ok()?)?
            .as_ref()
            .filter(|u| u.unit_id == expected_type)
    }

    pub(crate) fn duration(&self, key: &str, expected_type: i64) -> Option<i64> {
        let u = self.track(key, expected_type)?;
        Some((i64::from(u.removed_ms? - u.spawn_ms) + 500) / 1000)
    }

    pub(crate) fn controllers(
        &self,
        key: &str,
        expected_type: i64,
        spawner: PlayerId,
    ) -> Option<&[PlayerId]> {
        let u = self.track(key, expected_type)?;
        (u.owner == i64::try_from(spawner.get()).ok()? && !u.controllers.is_empty())
            .then_some(&u.controllers)
    }
}

// session.bin 为重复的 protobuf 信封，其他消息（包括位置帧）可以直接跳过。
pub(super) fn decode(bytes: &[u8], details: &Details) -> Result<UnitLifetimes> {
    let mut reader = BytesReader::from_bytes(bytes);
    let mut units = UnitLifetimes::default();
    while !reader.is_eof() {
        match reader.next_tag(bytes)? {
            10 => {
                let (ms, packet) = envelope(reader.read_bytes(bytes)?)?;
                match packet.get(..2) {
                    Some([0xd2, 0]) => {
                        if let Some((id, owner, unit_id)) = created(body(packet)?)?
                            && details.units.contains_key(&id)
                        {
                            units
                                .0
                                .entry(id)
                                .and_modify(|u| *u = None)
                                .or_insert_with(|| {
                                    Some(UnitTrack {
                                        unit_id,
                                        owner,
                                        spawn_ms: ms,
                                        removed_ms: None,
                                        controllers: Vec::new(),
                                    })
                                });
                        }
                    }
                    Some([0xd4, 0]) => {
                        let id = field_one(body(packet)?)?;
                        if details.units.contains_key(&id) {
                            let unit = units.0.entry(id).or_default();
                            match unit {
                                Some(u) if u.removed_ms.is_none() && ms >= u.spawn_ms => {
                                    u.removed_ms = Some(ms)
                                }
                                _ => *unit = None,
                            }
                        }
                    }
                    Some([0xd7, 0]) => {
                        if let Some((id, owner)) = controller_change(body(packet)?)?
                            && let Some(Some(u)) = units.0.get_mut(&id)
                            && u.removed_ms.is_none()
                            && ms >= u.spawn_ms
                        {
                            u.controllers.push(owner);
                        }
                    }
                    _ => {}
                }
            }
            tag => reader.read_unknown(bytes, tag)?,
        }
    }
    Ok(units)
}

fn envelope(bytes: &[u8]) -> Result<(u32, &[u8])> {
    let mut reader = BytesReader::from_bytes(bytes);
    let mut ms = 0;
    let mut packet = None;
    while !reader.is_eof() {
        match reader.next_tag(bytes)? {
            16 => ms = reader.read_uint32(bytes)?,
            26 => packet = Some(reader.read_bytes(bytes)?),
            tag => reader.read_unknown(bytes, tag)?,
        }
    }
    Ok((ms, packet.ok_or(Error::UnexpectedEndOfBuffer)?))
}

fn body(packet: &[u8]) -> Result<&[u8]> {
    match packet {
        [_, _, lo, hi, rest @ ..] if usize::from(u16::from_le_bytes([*lo, *hi])) == rest.len() => {
            Ok(rest)
        }
        _ => Err(Error::UnexpectedEndOfBuffer),
    }
}

fn created(bytes: &[u8]) -> Result<Option<(i64, i64, i64)>> {
    let mut reader = BytesReader::from_bytes(bytes);
    reader.read_varint64(bytes)?;
    if reader.read_bytes(bytes)? != b"Unit" {
        return Ok(None);
    }
    let id = reader.read_sint64(bytes)?;
    let owner = reader.read_sint64(bytes)?;
    Ok(Some((id, owner, field_one(reader.read_bytes(bytes)?)?)))
}

// Network ownership change: protobuf fields 1 = NetId, 2 = new controller.
fn controller_change(bytes: &[u8]) -> Result<Option<(i64, PlayerId)>> {
    let mut reader = BytesReader::from_bytes(bytes);
    let (mut id, mut owner) = (None, None);
    while !reader.is_eof() {
        match reader.next_tag(bytes)? {
            8 => id = Some(reader.read_int64(bytes)?),
            16 => owner = u64::try_from(reader.read_int64(bytes)?).ok().map(PlayerId),
            tag => reader.read_unknown(bytes, tag)?,
        }
    }
    Ok(id.zip(owner))
}

fn field_one(bytes: &[u8]) -> Result<i64> {
    let mut reader = BytesReader::from_bytes(bytes);
    while !reader.is_eof() {
        match reader.next_tag(bytes)? {
            8 => return reader.read_int64(bytes),
            tag => reader.read_unknown(bytes, tag)?,
        }
    }
    Err(Error::UnexpectedEndOfBuffer)
}
