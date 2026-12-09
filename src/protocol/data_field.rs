use crate::protocol::consts::{COORD_SEMICIRCLES_CALC, PSEUDO_EPOCH};
use crate::protocol::get_field_string_value::{
    get_field_key_from_string, get_field_string_value, FieldType,
};
use crate::protocol::get_field_type::get_field_type_fn;
use crate::protocol::io::{
    read_i16, read_i32, read_i64, read_i8, read_u16, read_u16_arr, read_u32, read_u32_arr,
    read_u64, read_u8, read_u8_arr, skip_bytes,
    write_u8, write_i8, write_u16, write_i16, write_u32, write_i32, write_u64, write_i64,
    write_f32, write_f64, write_bytes,
    Endian,
};
use crate::protocol::message_type::MessageType;
use crate::protocol::value::Value;
use crate::protocol::{
    DefinitionMessage, FieldDefinition, MatchFieldTypeFn,
};
use copyless::VecHelper;
use std::fmt::{Debug, Formatter};
use std::io::{Read, Result, Seek, Write};

#[derive(Clone, PartialEq)]
pub struct DataField {
    pub field_num: u8,

    pub value: Value,
}

impl Debug for DataField {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, " {{ t: {:?}, v: {:?} }}", &self.field_num, &self.value)
    }
}

impl DataField {
    pub fn new(fnum: u8, v: Value) -> Self {
        Self {
            field_num: fnum,
            value: v,
        }
    }

    pub fn parse_data_field<R: Read + Seek>(
        reader: &mut R,
        endian: Endian,
        message_type: MessageType,
        fields: &Vec<FieldDefinition>,
    ) -> Vec<DataField> {
        let mut values = Vec::with_capacity(fields.len());
        if message_type == MessageType::None {
            let size_sum: u8 = fields.iter().map(|field| field.size).sum();
            println!(
                "message_type == MessageType::None, skip_bytes: {}",
                size_sum
            );
            skip_bytes(reader, size_sum);
        } else {
            for fd in fields.iter() {
                let data = DataField::read_next_field(fd.size, fd.base_type.val, reader, endian);
                values
                    .alloc()
                    .init(DataField::new(fd.definition_number, data));
            }
            // check each value in case the raw value needs further processing
            let fields = get_field_type_fn(message_type);
            for v in &mut values {
                DataField::process_read_value(v, fields);
            }
        }
        values
    }

    #[allow(clippy::cognitive_complexity)]
    pub fn read_next_field<R>(size: u8, base_type: u8, reader: &mut R, endian: Endian) -> Value
    where
        R: Read + Seek,
    {
        match base_type {
            0 | 13 => {
                // enum / byte
                if size > 1 {
                    let c = read_u8_arr(reader, size);
                    if c.is_empty() {
                        Value::None
                    } else {
                        Value::ArrU8(c)
                    }
                } else {
                    match read_u8(reader) {
                        v => Value::U8(v),
                    }
                }
            }
            1 => {
                // sint8
                if size > 1 {
                    let c = read_u8_arr(reader, size);
                    if c.is_empty() {
                        Value::None
                    } else {
                        Value::ArrU8(c)
                    }
                } else {
                    match read_i8(reader) {
                        v => Value::I8(v),
                    }
                }
            }
            2 => {
                // uint8
                if size > 1 {
                    let c = read_u8_arr(reader, size);
                    if c.is_empty() {
                        Value::None
                    } else {
                        Value::ArrU8(c)
                    }
                } else {
                    match read_u8(reader) {
                        v => Value::U8(v),
                    }
                }
            }
            3 => {
                // sint16
                let number_of_values = size / 2;
                if number_of_values > 1 {
                    let c = read_u8_arr(reader, size);
                    if c.is_empty() {
                        Value::None
                    } else {
                        Value::ArrU8(c)
                    }
                } else {
                    let val = read_i16(reader, endian);
                    Value::I16(val)
                }
            }
            4 => {
                // uint16
                let number_of_values = size / 2;
                if number_of_values > 1 {
                    let c = read_u16_arr(reader, endian, number_of_values);
                    if c.is_empty() {
                        Value::None
                    } else {
                        Value::ArrU16(c)
                    }
                } else {
                    let val = read_u16(reader, endian);
                    Value::U16(val)
                }
            }
            5 => {
                // sint32
                let number_of_values = size / 4;
                if number_of_values > 1 {
                    let c = read_u8_arr(reader, size);
                    if c.is_empty() {
                        Value::None
                    } else {
                        Value::ArrU8(c)
                    }
                } else {
                    let val = read_i32(reader, endian);
                    Value::I32(val)
                }
            }
            6 => {
                // uint32
                let number_of_values = size / 4;
                if number_of_values > 1 {
                    let c = read_u32_arr(reader, endian, number_of_values);
                    if c.is_empty() {
                        Value::None
                    } else {
                        Value::ArrU32(c)
                    }
                } else {
                    let val = read_u32(reader, endian);
                    Value::U32(val)
                }
            }
            7 => {
                // string
                let mut buf: Vec<_> = Vec::with_capacity(size.into());
                let _ = reader.take(size.into()).read_to_end(&mut buf);
                if let Ok(string) = String::from_utf8(buf) {
                    Value::String(string)
                } else {
                    Value::None
                }
            }
            8 => {
                // float32
                let number_of_values = size / 4;
                if number_of_values > 1 {
                    let c = read_u8_arr(reader, size);
                    if c.is_empty() {
                        Value::None
                    } else {
                        Value::ArrU8(c)
                    }
                } else {
                    let uval = read_u32(reader, endian);
                    let val = f32::from_bits(uval);
                    Value::F32(val)
                }
            }
            9 => {
                // float64
                let number_of_values = size / 8;
                if number_of_values > 1 {
                    let c = read_u8_arr(reader, size);
                    if c.is_empty() {
                        Value::None
                    } else {
                        Value::ArrU8(c)
                    }
                } else {
                    let uval = read_u64(reader, endian);
                    let val = f64::from_bits(uval);
                    Value::F64(val)
                }
            }
            10 => {
                // uint8z
                if size > 1 {
                    let c = read_u8_arr(reader, size);
                    if c.is_empty() {
                        Value::None
                    } else {
                        Value::ArrU8(c)
                    }
                } else {
                    let val = read_u8(reader);
                    Value::U8(val)
                }
            }
            11 => {
                // uint16z
                let number_of_values = size / 2;
                if number_of_values > 1 {
                    let c = read_u8_arr(reader, size);
                    if c.is_empty() {
                        Value::None
                    } else {
                        Value::ArrU8(c)
                    }
                } else {
                    let val = read_u16(reader, endian);
                    Value::U16(val)
                }
            }
            12 => {
                // uint32z
                let number_of_values = size / 4;
                if number_of_values > 1 {
                    let c = read_u8_arr(reader, size);
                    if c.is_empty() {
                        Value::None
                    } else {
                        Value::ArrU8(c)
                    }
                } else {
                    let val = read_u32(reader, endian);
                    Value::U32(val)
                }
            }
            14 => {
                // sint64
                let number_of_values = size / 8;
                if number_of_values > 1 {
                    let c = read_u8_arr(reader, size);
                    if c.is_empty() {
                        Value::None
                    } else {
                        Value::ArrU8(c)
                    }
                } else {
                    let val = read_i64(reader, endian);
                    Value::I64(val)
                }
            }
            15 => {
                // uint64
                let number_of_values = size / 8;
                if number_of_values > 1 {
                    let c = read_u8_arr(reader, size);
                    if c.is_empty() {
                        Value::None
                    } else {
                        Value::ArrU8(c)
                    }
                } else {
                    let val = read_u64(reader, endian);
                    Value::U64(val)
                }
            }
            16 => {
                // uint64z
                let number_of_values = size / 8;
                if number_of_values > 1 {
                    let c = read_u8_arr(reader, size);
                    if c.is_empty() {
                        Value::None
                    } else {
                        Value::ArrU8(c)
                    }
                } else {
                    let val = read_u64(reader, endian);
                    Value::U64(val)
                }
            }
            _ => Value::None,
        }
    }

    #[allow(unused_must_use)]
    fn process_read_value(
        v: &mut DataField,
        fields: MatchFieldTypeFn,
    ) {
        match fields(v.field_num as usize) {
            FieldType::None => (),
            FieldType::Coordinates => {
                if let Value::I32(ref inner) = v.value {
                    let coord = *inner as f32 * COORD_SEMICIRCLES_CALC;
                    std::mem::replace(&mut v.value, Value::F32(coord));
                }
            }
            FieldType::Timestamp | FieldType::DateTime => {
                if let Value::U32(ref inner) = v.value {
                    let date = *inner + PSEUDO_EPOCH;
                    std::mem::replace(&mut v.value, Value::Time(date));
                }
            }
            FieldType::LocalDateTime => {
                if let Value::U32(ref inner) = v.value {
                    let time = *inner + PSEUDO_EPOCH - 3600;
                    std::mem::replace(&mut v.value, Value::Time(time));
                }
            }
            FieldType::String | FieldType::LocaltimeIntoDay => {}
            FieldType::Uint8
            | FieldType::Uint8Z
            | FieldType::Uint16
            | FieldType::Uint16Z
            | FieldType::Uint32
            | FieldType::Uint32Z
            | FieldType::Sint8 => {}
            f => {
                if let Value::U8(k) = v.value {
                    if let Some(t) = get_field_string_value(f, usize::from(k)) {
                        std::mem::replace(&mut v.value, Value::Enum(t));
                    }
                } else if let Value::U16(k) = v.value {
                    if let Some(t) = get_field_string_value(f, usize::from(k)) {
                        std::mem::replace(&mut v.value, Value::Enum(t));
                    }
                }
            }
        }
    }

    fn process_write_value(
        v: &DataField,
        fields: MatchFieldTypeFn,
        def_field: Option<&FieldDefinition>,
    ) -> Value {
        match fields(v.field_num as usize) {
            FieldType::None => Value::None,
            FieldType::Coordinates => match v.value {
                Value::F64(degrees) => Value::I32((degrees * (2_147_483_648.0 / 180.0)).round() as i32),
                Value::F32(degrees) => Value::I32((degrees / COORD_SEMICIRCLES_CALC) as i32),
                _ => Value::None,
            },
            FieldType::DateTime | FieldType::Timestamp => {
                if let Value::Time(ref inner) = v.value {
                    let date = *inner - PSEUDO_EPOCH;
                    return Value::U32(date);
                }
                Value::None
            }
            FieldType::LocalDateTime => {
                if let Value::Time(ref inner) = v.value {
                    let date = *inner - PSEUDO_EPOCH + 3600;
                    return Value::U32(date);
                }
                Value::None
            }
            FieldType::String | FieldType::LocaltimeIntoDay => v.clone().value,
            FieldType::Uint8
            | FieldType::Uint8Z
            | FieldType::Uint16
            | FieldType::Uint16Z
            | FieldType::Uint32
            | FieldType::Uint32Z
            | FieldType::Sint8 => v.value.clone(),
            f => {
                let v = v.clone();
                if let Value::Enum(k) = v.value {
                    if let Some(t) = get_field_key_from_string(f, k) {
                        match def_field {
                            None => {}
                            Some(def_field) => {
                                if def_field.size == 1 {
                                    return Value::U8(t as u8);
                                } else if def_field.size == 2 {
                                    return Value::U16(t as u16);
                                } else if def_field.size == 4 {
                                    return Value::U32(t as u32);
                                } else if def_field.size == 8 {
                                    return Value::U64(t as u64);
                                }
                            }
                        }
                    }
                }
                v.value
            }
        }
    }

    pub fn write_data_field<W: Write + Seek>(
        values: &Vec<DataField>,
        writer: &mut W,
        endian: Endian,
        message_type: MessageType,
        def_msg: &DefinitionMessage,
    ) -> Result<()> {
        let fields = get_field_type_fn(message_type);
        for (i, field) in values.iter().enumerate() {
            let def_field = def_msg.fields.get(i);
            let value = DataField::process_write_value(field, fields, def_field);
            match &value {
                Value::U8(v) => write_u8(writer, *v),
                Value::I8(v) => write_i8(writer, *v),
                Value::U16(v) => write_u16(writer, *v, endian),
                Value::I16(v) => write_i16(writer, *v, endian),
                Value::U32(v) => write_u32(writer, *v, endian),
                Value::I32(v) => write_i32(writer, *v, endian),
                Value::U64(v) => write_u64(writer, *v, endian),
                Value::I64(v) => write_i64(writer, *v, endian),
                Value::F32(v) => write_f32(writer, *v, endian),
                Value::F64(v) => write_f64(writer, *v, endian),
                Value::ArrU8(v) => write_bytes(writer, v),
                Value::ArrU16(v) => {
                    for val in v {
                        write_u16(writer, *val, endian)?;
                    }
                    Ok(())
                }
                Value::ArrU32(v) => {
                    for val in v {
                        write_u32(writer, *val, endian)?;
                    }
                    Ok(())
                }
                Value::Time(v) => write_u32(writer, *v, endian),
                Value::String(v) => write_bytes(writer, v.as_bytes()),
                Value::Enum(e) => {
                    println!(
                        "Write Enum({:?}) is unimplemented, def_field: {:?}",
                        e, def_field
                    );
                    DataField::write_none(writer, def_field)
                }
                Value::None => {
                    DataField::write_none(writer, def_field)
                }
            }?;
        }
        Ok(())
    }

    fn write_none<W: Write>(writer: &mut W, def_field: Option<&FieldDefinition>) -> Result<()> {
        if let Some(field) = def_field {
            write_bytes(writer, &vec![0; usize::from(field.size)])?;
        }
        Ok(())
    }
}
