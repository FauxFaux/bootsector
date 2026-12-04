extern crate bootsector;

use bootsector::Options;
use bootsector::{list_partitions, Partition};
use bootsector::{Attributes, Error};

#[test]
fn four_tee_gpt() {
    let parts = list_partitions(
        cursor(include_bytes!("test-data/4t-gpt.img")),
        &Options::default(),
    )
    .expect("success");

    assert_eq!(2, parts.len());

    assert_eq!(0, parts[0].id);
    assert_eq!(1024 * 1024, parts[0].first_byte);
    assert_eq!(3_000_999_346_176, parts[0].len);
    assert_eq!("", gpt_name(&parts[0]));

    assert_eq!(1, parts[1].id);
    assert_eq!(3_001_000_394_752, parts[1].first_byte);
    assert_eq!(999_786_618_368, parts[1].len);
    assert_eq!("", gpt_name(&parts[1]));

    // TODO: uuids
}

#[test]
fn fdisk_1m_part() {
    let parts = list_partitions(
        cursor(include_bytes!("test-data/fdisk-1m-part.img")),
        &Options::default(),
    )
    .expect("success");

    assert_eq!(1, parts.len());

    assert_eq!(0, parts[0].id);
    assert_eq!(34 * 512, parts[0].first_byte);
    assert_eq!(1024 * 1024, parts[0].len);

    // TODO: uuids
}

#[test]
fn fdisk_empty_gpt() {
    let parts = list_partitions(
        cursor(include_bytes!("test-data/fdisk-empty-gpt.img")),
        &Options::default(),
    )
    .expect("success");

    assert_eq!(0, parts.len());
}

#[test]
fn fdisk_empty_mbr() {
    let parts = list_partitions(
        cursor(include_bytes!("test-data/fdisk-empty-mbr.img")),
        &Options::default(),
    )
    .expect("success");

    assert_eq!(0, parts.len());
}

#[test]
fn ubu_raspi() {
    let parts = list_partitions(
        cursor(include_bytes!("test-data/mbr-ubuntu-raspi3-16.04.img")),
        &Options::default(),
    )
    .expect("success");

    assert_eq!(2, parts.len());

    assert_eq!(0, parts[0].id);
    match parts[0].attributes {
        Attributes::MBR {
            bootable,
            type_code,
        } => {
            assert_eq!(true, bootable);
            assert_eq!(12, type_code);
        }
        _ => panic!(),
    }
    assert_eq!(4194304, parts[0].first_byte);
    assert_eq!(134217728, parts[0].len);

    assert_eq!(1, parts[1].id);
    match parts[1].attributes {
        Attributes::MBR {
            bootable,
            type_code,
        } => {
            assert_eq!(false, bootable);
            assert_eq!(131, type_code);
        }
        _ => panic!(),
    }

    assert_eq!(138412032, parts[1].first_byte);
    assert_eq!(3860856832, parts[1].len);
}

#[test]
fn tiny() {
    let parts = list_partitions(
        cursor(include_bytes!("test-data/tiny.img")),
        &Options::default(),
    )
    .expect("success");

    assert_eq!(1, parts.len());

    assert_eq!(512, parts[0].first_byte);
    assert_eq!(512 * 7, parts[0].len);
}

#[test]
fn require_mbr() {
    let mut options = Options::default();
    options.gpt = bootsector::ReadGPT::Never;

    let parts = list_partitions(cursor(include_bytes!("test-data/4t-gpt.img")), &options).unwrap();

    assert_eq!(1, parts.len());
    match parts[0].attributes {
        Attributes::MBR {
            type_code,
            bootable: _,
        } => assert_eq!(0xEE, type_code),
        _ => panic!("not a protective partition on a gpt volume"),
    }
}

#[test]
fn require_gpt() {
    let mut options = Options::default();
    options.mbr = bootsector::ReadMBR::Never;

    assert!(matches!(
        list_partitions(
            cursor(include_bytes!("test-data/mbr-ubuntu-raspi3-16.04.img")),
            &options,
        )
        .unwrap_err(),
        Error::NotFound
    ));
}

#[test]
fn labels() {
    let mut options = Options::default();
    options.mbr = bootsector::ReadMBR::Never;
    let partitions =
        list_partitions(cursor(include_bytes!("test-data/labels.img")), &options).expect("success");

    assert_eq!(
        vec![
            "first".to_string(),
            "with spaces".to_string(),
            "!\"$%^&*()_+*&$%/,".to_string(),
            "£10, €20".to_string(),
            "héllɵ".to_string(),
            "東京都".to_string(),
            "123456789012345678901234567890123456".to_string(),
        ],
        partitions
            .into_iter()
            .map(|p| gpt_name(&p).to_string())
            .collect::<Vec<_>>()
    );
}

#[test]
fn find_short_gpt() {
    let partitions = list_partitions(
        cursor(include_bytes!("test-data/pirroman-short-header.img")),
        &Options::default(),
    )
    .expect("success");
    let v = "??".to_string();
    for x in &partitions {
        println!(
            "{}",
            match &x.attributes {
                Attributes::GPT { name, .. } => name,
                _ => &v,
            }
        );
    }
    assert_eq!(70, partitions.len());
}

fn cursor(bytes: &[u8]) -> &[u8] {
    bytes
}

fn gpt_name(part: &Partition) -> &str {
    match &part.attributes {
        Attributes::GPT { name, .. } => name,
        _ => panic!("not a GPT partition"),
    }
}

/// A protective MBR whose single 0xee partition starts at `first_lba`.
fn protective_mbr(first_lba: u32) -> Vec<u8> {
    let mut disc = vec![0u8; 512];
    disc[446 + 4] = 0xee;
    disc[446 + 8..446 + 12].copy_from_slice(&first_lba.to_le_bytes());
    disc[446 + 12..446 + 16].copy_from_slice(&1u32.to_le_bytes());
    disc[510] = 0x55;
    disc[511] = 0xaa;
    disc
}

#[test]
fn zero_sector_size() {
    let disc = protective_mbr(0);
    match list_partitions(cursor(&disc), &Options::default()) {
        Err(Error::InvalidStatic { .. }) => {}
        other => panic!("unexpected: {:?}", other),
    }
}

#[test]
fn header_larger_than_sector() {
    let mut disc = protective_mbr(1);
    let mut lba1 = vec![0u8; 512];
    lba1[0x00..0x08].copy_from_slice(b"EFI PART");
    lba1[0x08..0x0c].copy_from_slice(&[0, 0, 1, 0]);
    lba1[0x0c..0x10].copy_from_slice(&34652u32.to_le_bytes());
    disc.extend_from_slice(&lba1);
    match list_partitions(cursor(&disc), &Options::default()) {
        Err(Error::InvalidStatic { .. }) => {}
        other => panic!("unexpected: {:?}", other),
    }
}
