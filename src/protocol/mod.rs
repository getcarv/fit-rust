mod consts;
pub mod data_field;
mod get_field_offset;
mod get_field_scale;
mod get_field_string_value;
mod get_field_type;
pub mod io;
pub mod macros;
pub mod message_type;
pub mod value;

use crate::protocol::consts::{
    COMPRESSED_HEADER_LOCAL_MESSAGE_NUMBER_MASK, COMPRESSED_HEADER_MASK,
    COMPRESSED_HEADER_TIME_OFFSET_MASK, CRC_TABLE, DEFINITION_HEADER_MASK, DEVELOPER_FIELDS_MASK,
    FIELD_DEFINITION_BASE_ENDIAN, FIELD_DEFINITION_BASE_NUMBER, LOCAL_MESSAGE_NUMBER_MASK,
};
use crate::protocol::data_field::DataField;
use crate::protocol::get_field_string_value::FieldType;
use crate::protocol::io::{
    read_u8, read_u16, write_u8, write_u16, Endian,
};
use crate::protocol::message_type::MessageType;
use std::fmt::Debug;
use std::io::{Read, Result, Seek, Write};

/// Profile offset in physical units. Decode a raw number as raw / scale - offset.
pub use get_field_offset::get_field_offset_fn;
/// Profile scale in raw units per physical unit.
pub use get_field_scale::get_field_scale_fn;
pub use io::Endian as FitEndian;

pub type MatchScaleFn = fn(usize) -> Option<f32>;
pub type MatchOffsetFn = fn(usize) -> Option<i16>;
pub type MatchFieldTypeFn = fn(usize) -> FieldType;

#[derive(Debug, Clone)]
pub struct FitHeader {
    /// Indicates the length of this file header including header size. Minimum size is 12.
    pub header_size: u8,
    /// Protocol version number as provided in SDK
    pub protocol_version: u8,
    /// Profile version number as provided in SDK
    pub profile_version: u16,
    /// Length of the Data Records section in bytes. Does not include Header or CRC.
    pub data_size: u32,
    /// ASCII values for ".FIT".
    pub data_type: String,
    /// Contains the value of the CRC of Bytes 0 through 11, or may be set to 0x0000. Optional.
    pub crc: Option<u16>,
}

impl FitHeader {
    pub fn read_from<R: Read>(reader: &mut R) -> Result<Self> {
        let header_size = read_u8(reader);
        let protocol_version = read_u8(reader);
        let profile_version = read_u16(reader, Endian::Little);
        let data_size = io::read_u32(reader, Endian::Little);
        let mut data_type_buf = [0u8; 4];
        let _ = reader.read(&mut data_type_buf);
        let data_type = String::from_utf8_lossy(&data_type_buf).to_string();
        let crc = if header_size == 14 {
            Some(read_u16(reader, Endian::Little))
        } else {
            None
        };
        Ok(Self {
            header_size,
            protocol_version,
            profile_version,
            data_size,
            data_type,
            crc,
        })
    }

    pub fn write_to<W: Write>(&self, writer: &mut W) -> Result<()> {
        write_u8(writer, self.header_size)?;
        write_u8(writer, self.protocol_version)?;
        write_u16(writer, self.profile_version, Endian::Little)?;
        io::write_u32(writer, self.data_size, Endian::Little)?;
        writer.write_all(b".FIT")?;
        if let Some(crc) = self.crc {
            write_u16(writer, crc, Endian::Little)?;
        }
        Ok(())
    }
}

#[derive(Clone, Debug)]
pub enum FitMessage {
    Definition(FitDefinitionMessage),
    Data(FitDataMessage),
}

#[derive(Debug, Clone, PartialEq)]
pub struct FitDefinitionMessage {
    pub header: FitMessageHeader,
    pub data: DefinitionMessage,
}

impl FitDefinitionMessage {
    pub fn write_to<W: Write>(&self, writer: &mut W) -> Result<()> {
        self.header.write_to(writer)?;
        self.data.write_to(writer)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct DefinitionMessage {
    pub reserved: u8,
    pub endian: Endian,
    pub global_message_number: u16,
    pub num_fields: u8,
    pub fields: Vec<FieldDefinition>,
    pub dev_num_fields: Option<u8>,
    pub dev_fields: Option<Vec<DevFieldDefinition>>,
}

impl DefinitionMessage {
    pub fn read_from<R: Read>(reader: &mut R, dev_fields: bool) -> Result<Self> {
        let reserved = read_u8(reader);
        let endian_byte = read_u8(reader);
        let endian = if endian_byte == 0x0 { Endian::Little } else { Endian::Big };
        let global_message_number = read_u16(reader, endian);
        let num_fields = read_u8(reader);
        let mut fields = Vec::with_capacity(num_fields as usize);
        for _ in 0..num_fields {
            fields.push(FieldDefinition::read_from(reader));
        }
        let (dev_num_fields, dev_field_defs) = if dev_fields {
            let n = read_u8(reader);
            let mut defs = Vec::with_capacity(n as usize);
            for _ in 0..n {
                defs.push(DevFieldDefinition::read_from(reader));
            }
            (Some(n), Some(defs))
        } else {
            (None, None)
        };
        Ok(Self {
            reserved,
            endian,
            global_message_number,
            num_fields,
            fields,
            dev_num_fields,
            dev_fields: dev_field_defs,
        })
    }

    pub fn write_to<W: Write>(&self, writer: &mut W) -> Result<()> {
        write_u8(writer, self.reserved)?;
        let endian_byte = if self.endian == Endian::Big { 0x1u8 } else { 0x0u8 };
        write_u8(writer, endian_byte)?;
        // Always write definition in little endian (matching original #[bw(little)])
        write_u16(writer, self.global_message_number, Endian::Little)?;
        write_u8(writer, self.num_fields)?;
        for field in &self.fields {
            field.write_to(writer)?;
        }
        if let Some(n) = self.dev_num_fields {
            write_u8(writer, n)?;
            if let Some(ref defs) = self.dev_fields {
                for def in defs {
                    def.write_to(writer)?;
                }
            }
        }
        Ok(())
    }

    pub fn new(
        is_big: bool,
        num_fields: u8,
        fields: Vec<FieldDefinition>,
        msg_type: MessageType,
    ) -> Self {
        let endian = if is_big { Endian::Big } else { Endian::Little };
        Self {
            reserved: 0,
            endian,
            global_message_number: msg_type.to_primitive(),
            num_fields,
            fields,
            dev_num_fields: None,
            dev_fields: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FitDataMessage {
    pub header: FitMessageHeader,
    pub data: DataMessage,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DataMessage {
    pub message_type: MessageType,
    pub values: Vec<DataField>,
}

impl DataMessage {
    pub fn read_from<R: Read + Seek>(
        reader: &mut R,
        definition: &FitDefinitionMessage,
    ) -> Result<Self> {
        let message_type = message_type::parse_message_type(definition.data.global_message_number);
        let endian = definition.data.endian;
        let values = DataField::parse_data_field(reader, endian, message_type, &definition.data.fields);
        Ok(Self {
            message_type,
            values,
        })
    }

    pub fn write_to<W: Write + Seek>(
        &self,
        writer: &mut W,
        def_msg: &DefinitionMessage,
    ) -> Result<()> {
        DataField::write_data_field(&self.values, writer, Endian::Little, self.message_type, def_msg)
    }
}

#[derive(Debug, Copy, Clone, PartialEq)]
pub struct FieldDefinition {
    pub definition_number: u8,
    pub size: u8,
    pub base_type: FieldDefBaseType,
}

impl FieldDefinition {
    fn read_from<R: Read>(reader: &mut R) -> Self {
        let definition_number = read_u8(reader);
        let size = read_u8(reader);
        let base_type = FieldDefBaseType::read_from(reader);
        Self {
            definition_number,
            size,
            base_type,
        }
    }

    fn write_to<W: Write>(&self, writer: &mut W) -> Result<()> {
        write_u8(writer, self.definition_number)?;
        write_u8(writer, self.size)?;
        self.base_type.write_to(writer)
    }

    pub fn new(def_num: u8, size: u8, is_big: bool, val: u8) -> Self {
        Self {
            definition_number: def_num,
            size,
            base_type: FieldDefBaseType::new(is_big, val),
        }
    }
}

#[derive(Debug, Copy, Clone, PartialEq)]
pub struct FieldDefBaseType {
    pub val: u8,
    pub endian: Endian,
}

impl FieldDefBaseType {
    fn to_bytes(&self) -> u8 {
        if self.endian == Endian::Little {
            self.val
        } else {
            self.val | FIELD_DEFINITION_BASE_ENDIAN
        }
    }

    fn from_bytes(x: u8) -> FieldDefBaseType {
        let mut endian = Endian::Little;
        if x & FIELD_DEFINITION_BASE_ENDIAN == FIELD_DEFINITION_BASE_ENDIAN {
            endian = Endian::Big;
        }
        Self {
            val: x & FIELD_DEFINITION_BASE_NUMBER,
            endian,
        }
    }

    fn read_from<R: Read>(reader: &mut R) -> Self {
        Self::from_bytes(read_u8(reader))
    }

    fn write_to<W: Write>(&self, writer: &mut W) -> Result<()> {
        write_u8(writer, self.to_bytes())
    }

    pub fn new(is_big: bool, val: u8) -> Self {
        let endian = if is_big { Endian::Big } else { Endian::Little };
        Self { val, endian }
    }
}

#[derive(Debug, Copy, Clone, PartialEq)]
pub struct DevFieldDefinition {
    pub field_number: u8,
    pub size: u8,
    pub dev_data_index: u8,
}

impl DevFieldDefinition {
    fn read_from<R: Read>(reader: &mut R) -> Self {
        Self {
            field_number: read_u8(reader),
            size: read_u8(reader),
            dev_data_index: read_u8(reader),
        }
    }

    fn write_to<W: Write>(&self, writer: &mut W) -> Result<()> {
        write_u8(writer, self.field_number)?;
        write_u8(writer, self.size)?;
        write_u8(writer, self.dev_data_index)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct FitMessageHeader {
    pub compressed_header: bool,
    pub definition: bool,
    pub dev_fields: bool,
    pub local_num: u8,
    pub time_offset: Option<u8>,
}

impl FitMessageHeader {
    fn to_bytes(&self) -> u8 {
        if self.compressed_header {
            let mut x = self.time_offset.unwrap_or_default();
            x |= self.local_num << 5;
            x |= COMPRESSED_HEADER_MASK;
            x
        } else {
            let mut x = self.local_num;
            if self.definition {
                x |= DEFINITION_HEADER_MASK;
            }
            if self.dev_fields {
                x |= DEVELOPER_FIELDS_MASK;
            }
            x
        }
    }

    fn from_bytes(x: u8) -> FitMessageHeader {
        if (x & COMPRESSED_HEADER_MASK) == COMPRESSED_HEADER_MASK {
            Self {
                compressed_header: true,
                definition: false,
                dev_fields: false,
                local_num: (x & COMPRESSED_HEADER_LOCAL_MESSAGE_NUMBER_MASK) >> 5,
                time_offset: Some(x & COMPRESSED_HEADER_TIME_OFFSET_MASK),
            }
        } else {
            Self {
                compressed_header: false,
                definition: x & DEFINITION_HEADER_MASK == DEFINITION_HEADER_MASK,
                dev_fields: x & DEVELOPER_FIELDS_MASK == DEVELOPER_FIELDS_MASK,
                local_num: x & LOCAL_MESSAGE_NUMBER_MASK,
                time_offset: None,
            }
        }
    }

    pub fn read_from<R: Read>(reader: &mut R) -> Self {
        Self::from_bytes(read_u8(reader))
    }

    pub fn write_to<W: Write>(&self, writer: &mut W) -> Result<()> {
        write_u8(writer, self.to_bytes())
    }

    pub fn new(is_def: bool, local_num: u8) -> Self {
        Self {
            compressed_header: false,
            definition: is_def,
            dev_fields: false,
            local_num,
            time_offset: None,
        }
    }
}

pub(crate) fn fit_crc_get16(crc: u16, byte: u8) -> u16 {
    let mut tmp = CRC_TABLE[(crc & 0xF) as usize];
    let mut crc = (crc >> 4) & 0x0FFF;
    crc = crc ^ tmp ^ CRC_TABLE[(byte & 0xF) as usize];
    tmp = CRC_TABLE[(crc & 0xF) as usize];
    crc = (crc >> 4) & 0x0FFF;
    crc = crc ^ tmp ^ CRC_TABLE[((byte >> 4) & 0xF) as usize];
    crc
}

pub(crate) fn calculate_fit_crc(header: &[u8]) -> u16 {
    let mut crc: u16 = 0;
    for &byte in header {
        crc = fit_crc_get16(crc, byte);
    }
    crc
}

#[cfg(test)]
mod tests {
    use crate::protocol::calculate_fit_crc;

    #[test]
    fn fit_crc_get16_test() {
        let example_header: [u8; 12] = [
            0x0E, 0x10, 0x90, 0x05, 0xB3, 0x10, 0x00, 0x00, 0x2E, 0x46, 0x49, 0x54,
        ];
        let header_crc = calculate_fit_crc(&example_header);
        println!("The CRC of the FIT header is: 0x{:X}", header_crc);
        assert_eq!(0x800, header_crc);
    }
}
