use std::io::{Read, Result, Seek, SeekFrom, Write};

#[derive(Debug, Copy, Clone, PartialEq)]
pub enum Endian {
    Little,
    Big,
}

pub fn skip_bytes<R>(map: &mut R, s: u8)
where
    R: Seek,
{
    map.seek(SeekFrom::Current(s.into())).unwrap();
}

pub fn read_u8<R>(map: &mut R) -> u8
where
    R: Read,
{
    let mut buf: [u8; 1] = [0];
    let _ = map.read(&mut buf);
    buf[0]
}

pub fn read_u8_arr<R>(map: &mut R, size: u8) -> Vec<u8>
where
    R: Read,
{
    let mut buf: Vec<_> = Vec::with_capacity(size.into());
    let _ = map.take(size.into()).read_to_end(&mut buf);
    buf
}

pub fn read_i8<R>(map: &mut R) -> i8
where
    R: Read,
{
    read_u8(map) as i8
}

pub fn read_u16<R>(map: &mut R, endian: Endian) -> u16
where
    R: Read,
{
    let arr = arr2(map);
    if endian == Endian::Little {
        u16::from_le_bytes(arr)
    } else {
        u16::from_be_bytes(arr)
    }
}

pub fn read_u16_arr<R>(map: &mut R, endian: Endian, size: u8) -> Vec<u16>
where
    R: Read,
{
    (0..size)
        .filter_map(|_| match read_u16(map, endian) {
            v => Some(v),
        })
        .collect()
}

pub fn read_i16<R>(map: &mut R, endian: Endian) -> i16
where
    R: Read,
{
    let arr = arr2(map);
    if endian == Endian::Little {
        i16::from_le_bytes(arr)
    } else {
        i16::from_be_bytes(arr)
    }
}

pub fn read_i32<R>(map: &mut R, endian: Endian) -> i32
where
    R: Read,
{
    let arr = arr4(map);
    if endian == Endian::Little {
        i32::from_le_bytes(arr)
    } else {
        i32::from_be_bytes(arr)
    }
}

pub fn read_u32<R>(map: &mut R, endian: Endian) -> u32
where
    R: Read,
{
    let arr = arr4(map);
    if endian == Endian::Little {
        u32::from_le_bytes(arr)
    } else {
        u32::from_be_bytes(arr)
    }
}

pub fn read_u32_arr<R>(map: &mut R, endian: Endian, size: u8) -> Vec<u32>
where
    R: Read,
{
    (0..size)
        .filter_map(|_| match read_u32(map, endian) {
            v => Some(v),
        })
        .collect()
}

pub fn read_u64<R>(map: &mut R, endian: Endian) -> u64
where
    R: Read,
{
    let arr = arr8(map);
    if endian == Endian::Little {
        u64::from_le_bytes(arr)
    } else {
        u64::from_be_bytes(arr)
    }
}

pub fn read_i64<R>(map: &mut R, endian: Endian) -> i64
where
    R: Read,
{
    let arr = arr8(map);
    if endian == Endian::Little {
        i64::from_le_bytes(arr)
    } else {
        i64::from_be_bytes(arr)
    }
}

// Write helpers

pub fn write_u8<W: Write>(w: &mut W, v: u8) -> Result<()> {
    w.write_all(&[v])
}

pub fn write_i8<W: Write>(w: &mut W, v: i8) -> Result<()> {
    w.write_all(&[v as u8])
}

pub fn write_u16<W: Write>(w: &mut W, v: u16, endian: Endian) -> Result<()> {
    let bytes = if endian == Endian::Little { v.to_le_bytes() } else { v.to_be_bytes() };
    w.write_all(&bytes)
}

pub fn write_i16<W: Write>(w: &mut W, v: i16, endian: Endian) -> Result<()> {
    let bytes = if endian == Endian::Little { v.to_le_bytes() } else { v.to_be_bytes() };
    w.write_all(&bytes)
}

pub fn write_u32<W: Write>(w: &mut W, v: u32, endian: Endian) -> Result<()> {
    let bytes = if endian == Endian::Little { v.to_le_bytes() } else { v.to_be_bytes() };
    w.write_all(&bytes)
}

pub fn write_i32<W: Write>(w: &mut W, v: i32, endian: Endian) -> Result<()> {
    let bytes = if endian == Endian::Little { v.to_le_bytes() } else { v.to_be_bytes() };
    w.write_all(&bytes)
}

pub fn write_u64<W: Write>(w: &mut W, v: u64, endian: Endian) -> Result<()> {
    let bytes = if endian == Endian::Little { v.to_le_bytes() } else { v.to_be_bytes() };
    w.write_all(&bytes)
}

pub fn write_i64<W: Write>(w: &mut W, v: i64, endian: Endian) -> Result<()> {
    let bytes = if endian == Endian::Little { v.to_le_bytes() } else { v.to_be_bytes() };
    w.write_all(&bytes)
}

pub fn write_f32<W: Write>(w: &mut W, v: f32, endian: Endian) -> Result<()> {
    write_u32(w, v.to_bits(), endian)
}

pub fn write_f64<W: Write>(w: &mut W, v: f64, endian: Endian) -> Result<()> {
    write_u64(w, v.to_bits(), endian)
}

pub fn write_bytes<W: Write>(w: &mut W, v: &[u8]) -> Result<()> {
    w.write_all(v)
}

fn arr2<R>(map: &mut R) -> [u8; 2]
where
    R: Read,
{
    let mut buf: [u8; 2] = [0; 2];
    let _ = map.read(&mut buf);
    buf
}

pub fn arr4<R>(map: &mut R) -> [u8; 4]
where
    R: Read,
{
    let mut buf: [u8; 4] = [0; 4];
    let _ = map.read(&mut buf);
    buf
}

fn arr8<R>(map: &mut R) -> [u8; 8]
where
    R: Read,
{
    let mut buf: [u8; 8] = [0; 8];
    let _ = map.read(&mut buf);
    buf
}
