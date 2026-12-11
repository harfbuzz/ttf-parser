use ttf_parser::hvar::Table;
use ttf_parser::{GlyphId, NormalizedCoordinate};
use crate::{convert, Unit, Unit::*};

// Builds an `HVAR` table with no delta-set index maps, so that a glyph ID is used directly as
// the delta-set inner index, around an item variation store built from `data`.
//
// Offsets inside the store are relative to the store itself, which starts at 20:
//
//     0   format, variationRegionListOffset, itemVariationDataCount, offsets[0]
//     12  VariationRegionList: axisCount 2, regionCount 1, then 2 region axis records
//     28  ItemVariationData, from `data`
fn table_with(data: &[Unit]) -> Vec<u8> {
    let mut units = vec![
        UInt16(1), // majorVersion
        UInt16(0), // minorVersion
        UInt32(20), // itemVariationStoreOffset
        UInt32(0), // advanceWidthMappingOffset (NULL)
        UInt32(0), // lsbMappingOffset (NULL)
        UInt32(0), // rsbMappingOffset (NULL)

        UInt16(1), // format [item variation store]
        UInt32(12), // variationRegionListOffset
        UInt16(1), // itemVariationDataCount
        UInt32(28), // itemVariationDataOffsets[0]

        UInt16(2), // axisCount [variation region list]
        UInt16(1), // regionCount
        Int16(0), Int16(16384), Int16(16384), // region 0, axis 0: startCoord, peakCoord, endCoord
        Int16(0), Int16(0), Int16(0), // region 0, axis 1: startCoord, peakCoord, endCoord
    ];

    units.extend_from_slice(data);

    convert(&units)
}

// Coordinates for the two axes of the region list above. Axis 0 sits exactly on region 0's
// peak and axis 1's record is all zeros, which the spec treats as "no restriction", so region 0
// evaluates to a scalar of 1.0 and a delta charged against it appears unscaled in the result.
fn coords() -> [NormalizedCoordinate; 2] {
    [
        NormalizedCoordinate::from(16384i16),
        NormalizedCoordinate::from(0i16),
    ]
}

// A `regionIndexes` entry of 32768 with `axisCount` 2 puts the first region axis record at
// 32768 * 2 == 65536, past the u16 the region list is indexed by. The list holds one region,
// so the index is out of range however it is computed and the delta must be dropped.
#[test]
fn region_record_index_out_of_u16_range_drops_the_delta() {
    let data = table_with(&[
        UInt16(1), // itemCount
        UInt16(1), // wordDeltaCount
        UInt16(1), // regionIndexCount
        UInt16(32768), // regionIndexes[0]
        Int16(10), // deltaData [row 0]
    ]);

    let table = Table::parse(&data).unwrap();
    assert_eq!(table.advance_offset(GlyphId(0), &coords()), Some(0.0));
}

// `wordDeltaCount` is 0x7FFF with the LONG_WORDS flag set, so the row length is
// (0x7FFF + 1) * 2 == 65536, past the end of u16. The row is longer than the whole table,
// so row 1 has no data to read.
#[test]
fn long_words_row_length_out_of_u16_range_is_rejected() {
    let data = table_with(&[
        UInt16(2), // itemCount
        UInt16(0xFFFF), // wordDeltaCount (LONG_WORDS | 0x7FFF)
        UInt16(1), // regionIndexCount
        UInt16(0), // regionIndexes[0]
        Int32(10), // deltaData [row 0]
    ]);

    let table = Table::parse(&data).unwrap();
    assert_eq!(table.advance_offset(GlyphId(1), &coords()), None);
}

// Regression guard: a well-formed store still resolves each glyph to its own row, and an inner
// index past `itemCount` is still rejected.
#[test]
fn well_formed_store_resolves_each_row() {
    let data = table_with(&[
        UInt16(2), // itemCount
        UInt16(1), // wordDeltaCount
        UInt16(1), // regionIndexCount
        UInt16(0), // regionIndexes[0]
        Int16(10), // deltaData [row 0]
        Int16(20), // deltaData [row 1]
    ]);

    let table = Table::parse(&data).unwrap();
    assert_eq!(table.advance_offset(GlyphId(0), &coords()), Some(10.0));
    assert_eq!(table.advance_offset(GlyphId(1), &coords()), Some(20.0));
    assert_eq!(table.advance_offset(GlyphId(2), &coords()), None);
}
