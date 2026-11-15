// Origin 2016 numbers for the cross tabulation, copied from the measurement run
// re-workspace/scratch/stats-origin/m2/crosstab/fixtures.json (A.out.txt: full-precision report cells).
// Generated once; do not edit the numbers by hand.
#![allow(clippy::excessive_precision)]

pub struct FisherCase {
    pub name: &'static str,
    pub table: &'static [&'static [usize]],
    pub left: f64,
    pub right: f64,
    pub two_sided: f64,
}
pub const FISHER: &[FisherCase] = &[
    FisherCase {
        name: "fisher_0",
        table: &[&[3, 1], &[1, 3]],
        left: 0.9857142857496247,
        right: 0.24285714225638058,
        two_sided: 0.25714285650675583,
    },
    FisherCase {
        name: "fisher_1",
        table: &[&[1, 3], &[3, 1]],
        left: 0.24285714225638058,
        right: 0.9857142857496247,
        two_sided: 0.25714285650675583,
    },
    FisherCase {
        name: "fisher_2",
        table: &[&[6, 4], &[4, 6]],
        left: 0.9105522960048562,
        right: 0.32814089933496265,
        two_sided: 0.6562817986822607,
    },
    FisherCase {
        name: "fisher_3",
        table: &[&[4, 6], &[6, 4]],
        left: 0.32814089933496265,
        right: 0.9105522960048562,
        two_sided: 0.6562817986822607,
    },
    FisherCase {
        name: "fisher_4",
        table: &[&[5, 5], &[5, 5]],
        left: 0.6718591006527019,
        right: 0.671859100649558,
        two_sided: 1.0,
    },
    FisherCase {
        name: "fisher_5",
        table: &[&[10, 2], &[2, 10]],
        left: 0.9999463788331738,
        right: 0.0016644749785145597,
        two_sided: 0.003328949952776439,
    },
    FisherCase {
        name: "fisher_6",
        table: &[&[2, 10], &[10, 2]],
        left: 0.0016644749785145597,
        right: 0.9999463788331738,
        two_sided: 0.003328949952776439,
    },
    FisherCase {
        name: "fisher_7",
        table: &[&[1, 9], &[9, 1]],
        left: 0.0005466669553356879,
        right: 0.9999945874558878,
        two_sided: 0.0010933339106714568,
    },
    FisherCase {
        name: "fisher_8",
        table: &[&[9, 1], &[1, 9]],
        left: 0.9999945874558878,
        right: 0.0005466669553356879,
        two_sided: 0.0010933339106714568,
    },
    FisherCase {
        name: "fisher_9",
        table: &[&[7, 3], &[3, 7]],
        left: 0.9884929312467899,
        right: 0.08944770377024923,
        two_sided: 0.1009547725234593,
    },
    FisherCase {
        name: "fisher_10",
        table: &[&[8, 2], &[2, 8]],
        left: 0.9994533330446643,
        right: 0.011507068782610586,
        two_sided: 0.02301413753582071,
    },
    FisherCase {
        name: "fisher_11",
        table: &[&[12, 8], &[8, 12]],
        left: 0.9435831122657065,
        right: 0.17153361236883977,
        two_sided: 0.3430672247449341,
    },
    FisherCase {
        name: "fisher_12",
        table: &[&[15, 5], &[5, 15]],
        left: 0.999820016316607,
        right: 0.0019237636541857388,
        two_sided: 0.0038475273083743433,
    },
    FisherCase {
        name: "fisher_13",
        table: &[&[20, 10], &[10, 20]],
        left: 0.9979413160320287,
        right: 0.00969159412928736,
        two_sided: 0.019383188260174822,
    },
    FisherCase {
        name: "fisher_14",
        table: &[&[20, 20], &[20, 20]],
        left: 0.5883739133983948,
        right: 0.588373913390182,
        two_sided: 1.0,
    },
    FisherCase {
        name: "fisher_15",
        table: &[&[2, 8], &[8, 2]],
        left: 0.011507068782610586,
        right: 0.9994533330446643,
        two_sided: 0.02301413753582071,
    },
    FisherCase {
        name: "fisher_16",
        table: &[&[4, 1], &[1, 4]],
        left: 0.9960317460318948,
        right: 0.10317460317073592,
        two_sided: 0.2063492060820541,
    },
    FisherCase {
        name: "fisher_17",
        table: &[&[5, 2], &[2, 5]],
        left: 0.985431235431258,
        right: 0.14306526806504624,
        two_sided: 0.2861305357589754,
    },
    FisherCase {
        name: "fisher_18",
        table: &[&[6, 2], &[2, 6]],
        left: 0.9949494949494955,
        right: 0.065967365967359,
        two_sided: 0.13193473176607584,
    },
    FisherCase {
        name: "fisher_19",
        table: &[&[9, 3], &[3, 9]],
        left: 0.9983355250257381,
        right: 0.019562850613958207,
        two_sided: 0.021227325588220047,
    },
    FisherCase {
        name: "fisher_20",
        table: &[&[11, 4], &[4, 11]],
        left: 0.9985928346456858,
        right: 0.0134188646125559,
        two_sided: 0.026837729225635987,
    },
    FisherCase {
        name: "fisher_21",
        table: &[&[14, 6], &[6, 14]],
        left: 0.9980762363530659,
        right: 0.01282238846440478,
        two_sided: 0.014746152118593314,
    },
    FisherCase {
        name: "fisher_22",
        table: &[&[7, 7], &[7, 7]],
        left: 0.646804863821967,
        right: 0.6468048638219444,
        two_sided: 1.0,
    },
    FisherCase {
        name: "fisher_23",
        table: &[&[6, 6], &[6, 6]],
        left: 0.6578636735455345,
        right: 0.65786367354532,
        two_sided: 1.0,
    },
    FisherCase {
        name: "fisher_24",
        table: &[&[20, 10], &[8, 22]],
        left: 0.9996827149015619,
        right: 0.0020127277495856754,
        two_sided: 0.002330012849197871,
    },
    FisherCase {
        name: "fisher_25",
        table: &[&[3, 2], &[1, 4]],
        left: 0.9761904762208539,
        right: 0.26190476157060666,
        two_sided: 0.5238095228119526,
    },
    FisherCase {
        name: "fisher_26",
        table: &[&[4, 1], &[2, 3]],
        left: 0.9761904762208539,
        right: 0.26190476157060666,
        two_sided: 0.5238095228119526,
    },
    FisherCase {
        name: "fisher_27",
        table: &[&[7, 3], &[2, 8]],
        left: 0.997261252682708,
        right: 0.034889259302892744,
        two_sided: 0.03762800662018462,
    },
    FisherCase {
        name: "fisher_28",
        table: &[&[10, 5], &[3, 12]],
        left: 0.998745364161629,
        right: 0.012663843500650172,
        two_sided: 0.013918479339021017,
    },
    FisherCase {
        name: "fisher_29",
        table: &[&[5, 10], &[12, 3]],
        left: 0.012663843500650172,
        right: 0.998745364161629,
        two_sided: 0.013918479339021017,
    },
    FisherCase {
        name: "fisher_30",
        table: &[&[8, 3], &[2, 7]],
        left: 0.997261252682708,
        right: 0.034889259302892765,
        two_sided: 0.03762800662018462,
    },
    FisherCase {
        name: "fisher_31",
        table: &[&[9, 4], &[3, 8]],
        left: 0.9938609311080961,
        right: 0.049766359568511095,
        two_sided: 0.05590542846041502,
    },
    FisherCase {
        name: "fisher_32",
        table: &[&[14, 5], &[6, 15]],
        left: 0.9993840713239084,
        right: 0.005193351099425962,
        two_sided: 0.010386702198855957,
    },
    FisherCase {
        name: "fisher_33",
        table: &[&[5, 2], &[3, 6]],
        left: 0.9797202797462038,
        right: 0.1573426571415224,
        two_sided: 0.1776223773953186,
    },
    FisherCase {
        name: "fisher_34",
        table: &[&[8, 1], &[2, 9]],
        left: 0.9999404620147654,
        right: 0.0027387473207906602,
        two_sided: 0.0054774946380826695,
    },
    FisherCase {
        name: "fisher_35",
        table: &[&[2, 7], &[5, 3]],
        left: 0.11703002864513781,
        right: 0.98663101605987,
        two_sided: 0.1534348003432573,
    },
    FisherCase {
        name: "fisher_36",
        table: &[&[10, 3], &[2, 9]],
        left: 0.999677903198304,
        right: 0.006139068892028554,
        two_sided: 0.006461165693724791,
    },
    FisherCase {
        name: "fisher_37",
        table: &[&[5, 2], &[3, 5]],
        left: 0.9682983683389162,
        right: 0.214452214177919,
        two_sided: 0.3146853141528114,
    },
    FisherCase {
        name: "fisher_38",
        table: &[&[5, 0], &[3, 2]],
        left: 1.0,
        right: 0.22222222193851007,
        two_sided: 0.22222222193851016,
    },
    FisherCase {
        name: "fisher_39",
        table: &[&[1, 4], &[4, 1]],
        left: 0.10317460317073592,
        right: 0.9960317460318948,
        two_sided: 0.2063492060820541,
    },
    FisherCase {
        name: "fisher_40",
        table: &[&[0, 4], &[4, 0]],
        left: 0.01428571428629468,
        right: 1.0,
        two_sided: 0.02857142853666994,
    },
    FisherCase {
        name: "fisher_41",
        table: &[&[2, 3], &[3, 2]],
        left: 0.5000000012759196,
        right: 0.8968253945368427,
        two_sided: 1.0,
    },
    FisherCase {
        name: "fisher_42",
        table: &[&[3, 7], &[7, 3]],
        left: 0.08944770377024923,
        right: 0.9884929312467899,
        two_sided: 0.1009547725234593,
    },
    FisherCase {
        name: "fisher_43",
        table: &[&[13, 7], &[7, 13]],
        left: 0.9871776115355939,
        right: 0.05641688773429293,
        two_sided: 0.11283377547584095,
    },
    FisherCase {
        name: "fisher_44",
        table: &[&[25, 15], &[15, 25]],
        left: 0.9932961055773573,
        right: 0.021754777093104326,
        two_sided: 0.043509554190236055,
    },
    FisherCase {
        name: "fisher_45",
        table: &[&[30, 20], &[20, 30]],
        left: 0.9863441917174379,
        right: 0.035671201741146824,
        two_sided: 0.04932701002656592,
    },
    FisherCase {
        name: "fisher_46",
        table: &[&[18, 12], &[12, 18]],
        left: 0.9650756450068579,
        right: 0.09818148465877799,
        two_sided: 0.13310583965352019,
    },
    FisherCase {
        name: "fisher_47",
        table: &[&[40, 25], &[25, 40]],
        left: 0.9975923810513747,
        right: 0.006874931780233287,
        two_sided: 0.009282550731695038,
    },
    FisherCase {
        name: "fisher_48",
        table: &[&[50, 50], &[50, 50]],
        left: 0.5562077878581532,
        right: 0.556207787845889,
        two_sided: 1.0,
    },
    FisherCase {
        name: "fisher_49",
        table: &[&[2, 6], &[6, 2]],
        left: 0.065967365967359,
        right: 0.9949494949494955,
        two_sided: 0.13193473176607584,
    },
    FisherCase {
        name: "fisher_50",
        table: &[&[3, 9], &[9, 3]],
        left: 0.019562850613958207,
        right: 0.9983355250257381,
        two_sided: 0.021227325588220047,
    },
];

pub struct YatesCase {
    pub name: &'static str,
    pub table: &'static [&'static [usize]],
    pub chi_square: f64,
    pub p: f64,
}
pub const YATES: &[YatesCase] = &[
    YatesCase { name: "yates_0", table: &[&[3, 3], &[3, 2]], chi_square: 0.0, p: 1.0 },
    YatesCase { name: "yates_1", table: &[&[2, 2], &[2, 3]], chi_square: 0.0, p: 1.0 },
    YatesCase { name: "yates_2", table: &[&[5, 5], &[4, 5]], chi_square: 0.0, p: 1.0 },
    YatesCase { name: "yates_3", table: &[&[10, 9], &[9, 11]], chi_square: 0.024375, p: 0.8759345323295366 },
    YatesCase { name: "yates_4", table: &[&[3, 2], &[2, 3]], chi_square: 0.0, p: 1.0 },
    YatesCase { name: "yates_5", table: &[&[5, 4], &[4, 5]], chi_square: 0.0, p: 1.0 },
    YatesCase { name: "yates_6", table: &[&[6, 5], &[5, 6]], chi_square: 0.0, p: 1.0 },
    YatesCase { name: "yates_7", table: &[&[1, 1], &[1, 2]], chi_square: 0.0, p: 1.0 },
    YatesCase {
        name: "yates_8",
        table: &[&[20, 10], &[8, 22]],
        chi_square: 8.102678571428571,
        p: 0.004419987146148885,
    },
    YatesCase { name: "yates_9", table: &[&[7, 7], &[7, 7]], chi_square: 0.0, p: 1.0 },
];

pub struct RatioCase {
    pub name: &'static str,
    pub table: &'static [&'static [usize]],
    pub odds: [f64; 3],
    pub rr: [[f64; 3]; 4],
}
pub const RATIOS: &[RatioCase] = &[
    RatioCase {
        name: "orrr_0",
        table: &[&[5, 2], &[3, 5]],
        odds: [4.166666666666667, 0.47258754739183995, 36.736285598139915],
        rr: [
            [1.9047619047619047, 0.6938480384143443, 5.22898057350362],
            [0.525, 0.19124186558795364, 1.4412377705719353],
            [0.45714285714285713, 0.12603544470309883, 1.6581017532728752],
            [2.1875, 0.6030992959425627, 7.934275967809657],
        ],
    },
    RatioCase {
        name: "orrr_1",
        table: &[&[12, 5], &[3, 9]],
        odds: [7.2, 1.3526124296166473, 38.3258344111863],
        rr: [
            [2.823529411764706, 1.011152071829157, 7.88439104385017],
            [0.3541666666666667, 0.12683287706537602, 0.9889709252051645],
            [0.39215686274509803, 0.17521914526887658, 0.8776837985488916],
            [2.55, 1.13936249211087, 5.707138900064168],
        ],
    },
    RatioCase {
        name: "orrr_2",
        table: &[&[20, 5], &[10, 15]],
        odds: [6.0, 1.693179559274146, 21.261773332199297],
        rr: [
            [2.0, 1.1907572536989723, 3.3592069144020633],
            [0.5, 0.2976893134247431, 0.8398017286005158],
            [0.3333333333333333, 0.14292810851379734, 0.7773916010396595],
            [3.0, 1.2863529766241761, 6.996524409356936],
        ],
    },
];

pub struct KappaCase {
    pub name: &'static str,
    pub table: &'static [&'static [usize]],
    pub pearson: f64,
    pub lr: f64,
    pub kappa: f64,
    pub se: f64,
    pub lcl: f64,
    pub ucl: f64,
    pub z: f64,
    pub p_one: f64,
    pub p_two: f64,
    pub bowker: f64,
    pub bowker_df: f64,
    pub bowker_p: f64,
}
pub const KAPPA: &[KappaCase] = &[
    KappaCase {
        name: "kappa_2x2_ab",
        table: &[&[20, 5], &[10, 15]],
        pearson: 8.333333333333334,
        lr: 8.630462173553422,
        kappa: 0.3999999999999999,
        se: 0.12699606293110036,
        lcl: 0.15109229047666106,
        ucl: 0.6489077095233388,
        z: 2.886751345948128,
        p_one: 0.0019462085613893214,
        p_two: 0.0038924171227786427,
        bowker: 1.6666666666666667,
        bowker_df: 1.0,
        bowker_p: 0.19670560230546696,
    },
    KappaCase {
        name: "kappa_3x3_a",
        table: &[&[12, 4, 2], &[3, 10, 5], &[1, 6, 14]],
        pearson: 26.409623015873017,
        lr: 26.142239924320073,
        kappa: 0.44583333333333325,
        se: 0.0962569096106029,
        lcl: 0.2571732572334242,
        ucl: 0.6344934094332423,
        z: 4.762623415332559,
        p_one: 9.554612700760736e-07,
        p_two: 1.9109225401521473e-06,
        bowker: 0.5670995670995671,
        bowker_df: 3.0,
        bowker_p: 0.9039211071058654,
    },
    KappaCase {
        name: "kappa_3x3_b",
        table: &[&[20, 1, 0], &[4, 15, 3], &[2, 2, 9]],
        pearson: 51.16440539517462,
        lr: 51.010778312621326,
        kappa: 0.6702649656526005,
        se: 0.0828094847053704,
        lcl: 0.5079613580517541,
        ucl: 0.8325685732534469,
        z: 7.043235794706317,
        p_one: 9.391298717241988e-13,
        p_two: 1.8782597434483975e-12,
        bowker: 4.0,
        bowker_df: 3.0,
        bowker_p: 0.2614644474264055,
    },
    KappaCase {
        name: "kappa_3x3_c",
        table: &[&[7, 2, 1], &[6, 8, 4], &[3, 5, 9]],
        pearson: 10.667349439775911,
        lr: 10.421294107296982,
        kappa: 0.30361090641120114,
        se: 0.10968127103232488,
        lcl: 0.08863956540926812,
        ucl: 0.5185822474131342,
        z: 2.948270618352133,
        p_one: 0.001597785956480716,
        p_two: 0.003195571912961432,
        bowker: 3.111111111111111,
        bowker_df: 3.0,
        bowker_p: 0.3748101833534989,
    },
];

/// Numeric 2 x 2 coded 1/2 (counts 5 2 / 3 5): the whole report.
pub const NUM2X2_TABLE: &[&[usize]] = &[&[5, 2], &[3, 5]];
pub const NUM2X2_PEARSON: f64 = 1.7267219387755102;
pub const NUM2X2_PEARSON_P: f64 = 0.18883007800059204;
pub const NUM2X2_LR: f64 = 1.7669132286932254;
pub const NUM2X2_LR_P: f64 = 0.18376455281013848;
pub const NUM2X2_LINEAR_ASSOCIATION: f64 = 1.61160714285714;
pub const NUM2X2_LINEAR_P: f64 = 0.20426603430054502;
pub const NUM2X2_CONTINUITY: f64 = 0.6325733418367347;
pub const NUM2X2_CONTINUITY_P: f64 = 0.42641296474659196;
pub const NUM2X2_FISHER_LEFT: f64 = 0.9682983683389162;
pub const NUM2X2_FISHER_RIGHT: f64 = 0.214452214177919;
pub const NUM2X2_FISHER_TWO: f64 = 0.3146853141528114;
pub const NUM2X2_KAPPA: f64 = 0.33628318584070793;
pub const NUM2X2_KAPPA_SE: f64 = 0.24055482110435694;
pub const NUM2X2_KAPPA_LCL: f64 = -0.1351955998313073;
pub const NUM2X2_KAPPA_UCL: f64 = 0.8077619715127231;
pub const NUM2X2_KAPPA_Z: f64 = 1.3140479210346592;
pub const NUM2X2_KAPPA_P_ONE: f64 = 0.0944150391079416;
pub const NUM2X2_KAPPA_P_TWO: f64 = 0.1888300782158832;
pub const NUM2X2_BOWKER_CHISQ: f64 = 0.2;
pub const NUM2X2_BOWKER_P: f64 = 0.6547208561127431;
