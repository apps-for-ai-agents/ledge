pub const PALETTE: [[u8; 3]; 64] = [
    [24, 20, 37],
    [52, 42, 66],
    [255, 255, 248],
    [84, 148, 222],
    [108, 170, 232],
    [138, 192, 240],
    [172, 214, 246],
    [208, 234, 250],
    [255, 244, 196],
    [232, 244, 240],
    [218, 232, 248],
    [184, 204, 236],
    [180, 196, 236],
    [150, 168, 224],
    [124, 142, 206],
    [138, 206, 176],
    [100, 178, 156],
    [72, 146, 138],
    [52, 114, 116],
    [34, 108, 72],
    [64, 160, 72],
    [116, 204, 82],
    [186, 234, 108],
    [56, 34, 40],
    [90, 52, 48],
    [134, 80, 58],
    [174, 112, 72],
    [208, 150, 96],
    [48, 50, 72],
    [80, 86, 112],
    [118, 126, 152],
    [164, 172, 194],
    [216, 222, 234],
    [108, 58, 40],
    [166, 102, 56],
    [216, 152, 86],
    [242, 198, 128],
    [184, 104, 28],
    [248, 186, 46],
    [255, 230, 112],
    [142, 32, 56],
    [222, 58, 66],
    [252, 126, 104],
    [84, 42, 122],
    [138, 78, 192],
    [196, 142, 236],
    [26, 88, 120],
    [42, 150, 172],
    [104, 210, 210],
    [252, 204, 164],
    [216, 148, 118],
    [248, 132, 180],
    [118, 100, 90],
    [150, 132, 114],
    [178, 160, 134],
    [30, 28, 44],
    [88, 214, 112],
    [30, 120, 62],
    [70, 120, 220],
    [40, 70, 150],
    [255, 150, 60],
    [86, 74, 72],
    [200, 186, 158],
    [255, 0, 255],
];

pub const INK: u8 = 0;
pub const INK2: u8 = 1;
pub const WHITE: u8 = 2;
pub const SKY0: u8 = 3;
pub const SKY1: u8 = 4;
pub const SKY2: u8 = 5;
pub const SKY3: u8 = 6;
pub const SKY4: u8 = 7;
pub const SUN: u8 = 8;
pub const HALO: u8 = 9;
pub const CL_S: u8 = 10;
pub const CL_D: u8 = 11;
pub const MT_L: u8 = 12;
pub const MT: u8 = 13;
pub const MT_D: u8 = 14;
pub const HL_L: u8 = 15;
pub const HL: u8 = 16;
pub const HL_D: u8 = 17;
pub const TREE: u8 = 18;
pub const GR_D: u8 = 19;
pub const GR: u8 = 20;
pub const GR_L: u8 = 21;
pub const GR_LL: u8 = 22;
pub const DT_DD: u8 = 23;
pub const DT_D: u8 = 24;
pub const DT: u8 = 25;
pub const DT_L: u8 = 26;
pub const ST_DD: u8 = 28;
pub const ST_D: u8 = 29;
pub const ST: u8 = 30;
pub const ST_L: u8 = 31;
pub const ST_LL: u8 = 32;
pub const WD_D: u8 = 33;
pub const WD: u8 = 34;
pub const WD_L: u8 = 35;
pub const WD_LL: u8 = 36;
pub const AU_D: u8 = 37;
pub const AU: u8 = 38;
pub const AU_L: u8 = 39;
pub const RD_D: u8 = 40;
pub const RD: u8 = 41;
pub const RD_L: u8 = 42;
pub const PU_D: u8 = 43;
pub const PU: u8 = 44;
pub const PU_L: u8 = 45;
pub const TL_D: u8 = 46;
pub const TL: u8 = 47;
pub const TL_L: u8 = 48;
pub const SK: u8 = 49;
pub const SK_D: u8 = 50;
pub const PK: u8 = 51;
pub const FL_D: u8 = 52;
pub const FL: u8 = 53;
pub const FL_L: u8 = 54;
pub const BAR: u8 = 55;
pub const OK: u8 = 56;
pub const OK_D: u8 = 57;
pub const BL: u8 = 58;
pub const BL_D: u8 = 59;
pub const FIRE: u8 = 60;
pub const FL_DD: u8 = 61;
pub const FL_LL: u8 = 62;
pub const CLEAR: u8 = 63;

pub const DARK: [u8; 64] = [
    INK, INK, ST_L, SKY0, SKY0, SKY1, SKY2, SKY3, AU_L, SKY4, CL_D, MT_L, MT, MT_D, MT_D, HL, HL_D, TREE, TREE, INK2, GR_D, GR, GR_L, INK, DT_DD, DT_D,
    DT, DT_L, INK, ST_DD, ST_D, ST, ST_L, DT_D, WD_D, WD, WD_L, WD_D, AU_D, AU, INK2, RD_D, RD, INK2, PU_D, PU, INK2, TL_D, TL, SK_D, WD, RD, FL_DD,
    FL_D, FL, INK, OK_D, INK2, BL_D, INK2, AU, DT_DD, FL_L, CLEAR,
];

pub fn ink(c: u8) -> Option<u8> {
    Some(match c {
        b'K' => INK,
        b'k' => INK2,
        b'W' => WHITE,
        b'h' => WD_D,
        b'H' => WD,
        b'f' => SK,
        b'F' => SK_D,
        b't' => TL,
        b'T' => TL_L,
        b'd' => TL_D,
        b'r' => RD,
        b'R' => RD_L,
        b'x' => RD_D,
        b'b' => DT_D,
        b'B' => DT,
        b'e' => DT_L,
        b'y' => AU,
        b'Y' => AU_L,
        b'g' => AU_D,
        b'j' => SUN,
        b'p' => PU,
        b'P' => PU_L,
        b'q' => PU_D,
        b's' => ST,
        b'S' => ST_L,
        b'z' => ST_D,
        b'Z' => ST_LL,
        b'm' => ST_DD,
        b'w' => WD,
        b'v' => WD_L,
        b'V' => WD_LL,
        b'u' => WD_D,
        b'G' => GR,
        b'l' => GR_L,
        b'L' => GR_LL,
        b'n' => GR_D,
        b'o' => OK,
        b'O' => OK_D,
        b'c' => PK,
        b'a' => BL,
        b'A' => BL_D,
        b'i' => FIRE,
        b'C' => CL_S,
        _ => return None,
    })
}
