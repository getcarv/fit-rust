use fit_rust::protocol::data_field::DataField;
use fit_rust::protocol::io::Endian;
use fit_rust::protocol::message_type::MessageType;
use fit_rust::protocol::value::Value;
use fit_rust::protocol::{
    DataMessage, DefinitionMessage, FieldDefinition, FitDataMessage, FitDefinitionMessage,
    FitHeader, FitMessage, FitMessageHeader,
};
use fit_rust::Fit;

const BASE_TYPE_ENUM: u8 = 0x00;
const BASE_TYPE_UINT16: u8 = 0x84;
const BASE_TYPE_SINT32: u8 = 0x85;
const BASE_TYPE_UINT32: u8 = 0x86;

/// Build a minimal but realistic FIT structure with FileId, Activity, Session, and Record messages.
fn build_test_fit() -> Fit {
    let header = FitHeader {
        header_size: 14,
        protocol_version: 16,
        profile_version: 2101,
        data_type: ".FIT".into(),
        data_size: 0,
        crc: Some(0),
    };

    let mut messages = Vec::new();

    // FileId definition + data
    let file_id_def = FitDefinitionMessage {
        header: FitMessageHeader::new(true, 0),
        data: DefinitionMessage {
            reserved: 0,
            endian: Endian::Little,
            global_message_number: MessageType::FileId as u16,
            num_fields: 4,
            fields: vec![
                FieldDefinition::new(0, 1, false, BASE_TYPE_ENUM),
                FieldDefinition::new(1, 2, false, BASE_TYPE_UINT16),
                FieldDefinition::new(2, 2, false, BASE_TYPE_UINT16),
                FieldDefinition::new(3, 4, false, BASE_TYPE_UINT32),
            ],
            dev_num_fields: None,
            dev_fields: None,
        },
    };
    messages.push(FitMessage::Definition(file_id_def));

    let file_id_data = FitDataMessage {
        header: FitMessageHeader::new(false, 0),
        data: DataMessage {
            message_type: MessageType::FileId,
            values: vec![
                DataField::new(0, Value::U8(4)),
                DataField::new(1, Value::U16(341)),
                DataField::new(2, Value::U16(0)),
                DataField::new(3, Value::U32(12345678)),
            ],
        },
    };
    messages.push(FitMessage::Data(file_id_data));

    // Record definition + data (2 GPS points)
    let record_def = FitDefinitionMessage {
        header: FitMessageHeader::new(true, 1),
        data: DefinitionMessage {
            reserved: 0,
            endian: Endian::Little,
            global_message_number: MessageType::Record as u16,
            num_fields: 4,
            fields: vec![
                FieldDefinition::new(253, 4, false, BASE_TYPE_UINT32),
                FieldDefinition::new(0, 4, false, BASE_TYPE_SINT32),
                FieldDefinition::new(1, 4, false, BASE_TYPE_SINT32),
                FieldDefinition::new(2, 2, false, BASE_TYPE_UINT16),
            ],
            dev_num_fields: None,
            dev_fields: None,
        },
    };
    messages.push(FitMessage::Definition(record_def));

    for i in 0..2 {
        let record_data = FitDataMessage {
            header: FitMessageHeader::new(false, 1),
            data: DataMessage {
                message_type: MessageType::Record,
                values: vec![
                    DataField::new(253, Value::Time(1704067200 + i * 10)),
                    DataField::new(0, Value::F32(47.0 + i as f32 * 0.001)),
                    DataField::new(1, Value::F32(11.0 + i as f32 * 0.001)),
                    DataField::new(2, Value::U16(3000 + i as u16 * 10)),
                ],
            },
        };
        messages.push(FitMessage::Data(record_data));
    }

    Fit {
        header,
        data: messages,
    }
}

#[test]
fn write_and_read_roundtrip() {
    let fit = build_test_fit();

    // Write to a temp file
    let tmp = tempfile::NamedTempFile::new().unwrap();
    fit.write(tmp.path()).unwrap();

    // Read back
    let bytes = std::fs::read(tmp.path()).unwrap();
    assert!(!bytes.is_empty(), "written file should not be empty");

    let fit2 = Fit::read(bytes).unwrap();

    // Structural equality
    assert_eq!(fit2.header.header_size, 14);
    assert_eq!(fit2.header.data_type, ".FIT");
    assert_eq!(fit2.data.len(), fit.data.len());
}

#[test]
fn roundtrip_preserves_message_types() {
    let fit = build_test_fit();

    let tmp = tempfile::NamedTempFile::new().unwrap();
    fit.write(tmp.path()).unwrap();
    let bytes = std::fs::read(tmp.path()).unwrap();
    let fit2 = Fit::read(bytes).unwrap();

    // Count definitions and data messages
    let def_count = fit2
        .data
        .iter()
        .filter(|m| matches!(m, FitMessage::Definition(_)))
        .count();
    let data_count = fit2
        .data
        .iter()
        .filter(|m| matches!(m, FitMessage::Data(_)))
        .count();

    assert_eq!(def_count, 2, "should have 2 definition messages");
    assert_eq!(
        data_count, 3,
        "should have 3 data messages (1 FileId + 2 Records)"
    );

    // Verify message types
    let data_types: Vec<_> = fit2
        .data
        .iter()
        .filter_map(|m| match m {
            FitMessage::Data(d) => Some(d.data.message_type),
            _ => None,
        })
        .collect();

    assert_eq!(data_types[0], MessageType::FileId);
    assert_eq!(data_types[1], MessageType::Record);
    assert_eq!(data_types[2], MessageType::Record);
}

#[test]
fn roundtrip_preserves_field_values() {
    let fit = build_test_fit();

    let tmp = tempfile::NamedTempFile::new().unwrap();
    fit.write(tmp.path()).unwrap();
    let bytes = std::fs::read(tmp.path()).unwrap();
    let fit2 = Fit::read(bytes).unwrap();

    // Check FileId data fields
    let file_id = fit2
        .data
        .iter()
        .find_map(|m| match m {
            FitMessage::Data(d) if d.data.message_type == MessageType::FileId => Some(&d.data),
            _ => None,
        })
        .expect("should have a FileId data message");

    // field 0 = type (raw U8(4) becomes Enum("activity") after process_read_value)
    assert_eq!(file_id.values[0].field_num, 0);
    assert_eq!(file_id.values[0].value, Value::Enum("activity"));

    // field 1 = manufacturer (Garmin ID for values > known range stays as U16)
    assert_eq!(file_id.values[1].field_num, 1);
    assert_eq!(file_id.values[1].value, Value::U16(341));

    // field 3 = serial_number
    assert_eq!(file_id.values[3].field_num, 3);
    assert_eq!(file_id.values[3].value, Value::U32(12345678));
}

#[test]
fn crc_is_valid_after_write() {
    let fit = build_test_fit();

    let tmp = tempfile::NamedTempFile::new().unwrap();
    fit.write(tmp.path()).unwrap();
    let bytes = std::fs::read(tmp.path()).unwrap();

    // Verify header CRC (bytes 0..12, CRC at bytes 12..14)
    assert!(bytes.len() >= 14, "file too short for header");
    let header_data = &bytes[0..12];
    let header_crc = u16::from_le_bytes([bytes[12], bytes[13]]);

    let mut crc: u16 = 0;
    for &b in header_data {
        crc = fit_crc_get16(crc, b);
    }
    assert_eq!(crc, header_crc, "header CRC mismatch");

    // Verify body CRC (last 2 bytes of file)
    let header_size = bytes[0] as usize;
    let data_size = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]) as usize;
    let body = &bytes[header_size..header_size + data_size];
    let body_crc_expected = u16::from_le_bytes([
        bytes[header_size + data_size],
        bytes[header_size + data_size + 1],
    ]);

    let mut crc: u16 = 0;
    for &b in body {
        crc = fit_crc_get16(crc, b);
    }
    assert_eq!(crc, body_crc_expected, "body CRC mismatch");
}

/// Replicate the CRC algorithm from fit-rust for verification
fn fit_crc_get16(crc: u16, byte: u8) -> u16 {
    const CRC_TABLE: [u16; 16] = [
        0x0000, 0xCC01, 0xD801, 0x1400, 0xF001, 0x3C00, 0x2800, 0xE401, 0xA001, 0x6C00, 0x7800,
        0xB401, 0x5000, 0x9C01, 0x8801, 0x4400,
    ];
    let mut tmp = CRC_TABLE[(crc & 0xF) as usize];
    let mut crc = (crc >> 4) & 0x0FFF;
    crc = crc ^ tmp ^ CRC_TABLE[(byte & 0xF) as usize];
    tmp = CRC_TABLE[(crc & 0xF) as usize];
    crc = (crc >> 4) & 0x0FFF;
    crc = crc ^ tmp ^ CRC_TABLE[((byte >> 4) & 0xF) as usize];
    crc
}

#[test]
fn double_roundtrip_produces_identical_bytes() {
    let fit = build_test_fit();

    // First write
    let tmp1 = tempfile::NamedTempFile::new().unwrap();
    fit.write(tmp1.path()).unwrap();
    let bytes1 = std::fs::read(tmp1.path()).unwrap();

    // Read back and write again
    let fit2 = Fit::read(bytes1.clone()).unwrap();
    let tmp2 = tempfile::NamedTempFile::new().unwrap();
    fit2.write(tmp2.path()).unwrap();
    let bytes2 = std::fs::read(tmp2.path()).unwrap();

    assert_eq!(
        bytes1, bytes2,
        "double roundtrip should produce identical bytes"
    );
}

#[test]
fn encodes_precise_degrees_and_raw_altitude() {
    let mut fit = build_test_fit();
    for message in &mut fit.data {
        if let FitMessage::Data(record) = message {
            if record.data.message_type == MessageType::Record {
                record.data.values[1].value = Value::F64(45.1234567);
                record.data.values[2].value = Value::F64(-115.3456789);
                record.data.values[3].value = Value::U16(32_500); // 6,000 m
            }
        }
    }
    let bytes = fit.to_bytes().unwrap();
    let end = bytes.len() - 2;
    assert_eq!(
        i32::from_le_bytes(bytes[end - 10..end - 6].try_into().unwrap()),
        538_343_808
    );
    assert_eq!(
        i32::from_le_bytes(bytes[end - 6..end - 2].try_into().unwrap()),
        -1_376_127_552
    );
    assert_eq!(
        u16::from_le_bytes(bytes[end - 2..end].try_into().unwrap()),
        32_500
    );
    let parsed = Fit::read(bytes).unwrap();
    let FitMessage::Data(last) = parsed.data.last().unwrap() else {
        panic!("missing record")
    };
    assert_eq!(last.data.values[3].value, Value::U16(32_500));
}

#[test]
fn twelve_byte_header_is_included_in_file_crc() {
    let mut fit = build_test_fit();
    fit.header.header_size = 12;
    fit.header.crc = None;
    let bytes = fit.to_bytes().unwrap();
    assert_eq!(bytes.into_iter().fold(0, fit_crc_get16), 0);
}
