// Addresses in the three copies of the rules library.
pub struct Lib { pub base: u32, pub update: u32, pub moves: u32, pub war: u32, pub timers: u32, pub turn_timer: u32, pub verify: u32, pub verify_ret: u32, pub dirty: u32, pub do_turn: u32, pub init_core: u32, pub mp_option: u32, pub alive: u32, pub active: u32, pub auto: u32, pub human: u32, pub busy: u32, pub ready: u32, pub set_auto: u32, pub first: u32, pub mission: u32, pub next: u32, pub players: u32, pub player: u32, pub gc: u32, pub control: u32, pub net: u32, pub count: u32, pub turn: u32, pub f_path: u32, pub f_step: u32, pub f_route: u32, pub f_border: u32, pub f_area: u32, pub f_plotgroup: u32, pub group: u32, pub assign: u32, pub units: u32, pub site_human: u32, pub site_computer: u32, pub head: u32, pub by_id: u32, pub next_node: u32, pub player_turn: u32, pub turn_units: u32, pub city_turn: u32, pub path: u32, pub valid: u32, pub cost: u32, pub domain: u32, pub groups: u32, pub sight: u32, pub player_groups: u32, pub plot_groups: u32, pub help1: u32, pub help2: u32 }
pub static LIBS: [Lib; 3] = [
    // cvgamecoredll.dll
    Lib { base: 0x10000000, update: 0x10075d40, moves: 0x10063c00, war: 0x10063b30, timers: 0x10063d60, turn_timer: 0x10069370, verify: 0x10159fc0, verify_ret: 0x1007606d, dirty: 0x60, do_turn: 0x10075820, init_core: 0x10129460, mp_option: 0x1011ba90, alive: 0x10129750, active: 0x10129770, auto: 0x101297b0, human: 0x10129430, busy: 0x1013f6f0, ready: 0x1013f5e0, set_auto: 0x10159bd0, first: 0x1013b070, mission: 0x10199660, next: 0x10136b00, players: 0x13, player: 0x1015cea0, gc: 0x10002130, control: 0x101b01e0, net: 0x10062450, count: 0x101b01c0, turn: 0x10062530, f_path: 0x100df5b0, f_step: 0x101b02a0, f_route: 0x101b02b0, f_border: 0x101b02c0, f_area: 0x101b02d0, f_plotgroup: 0x101b02e0, group: 0x10199f40, assign: 0x10076250, units: 0x10166190, site_human: 0x10166275, site_computer: 0x101663ae, head: 0x1012ff10, by_id: 0x1012a410, next_node: 0x1012ff00, player_turn: 0x10159180, turn_units: 0x1013e9b0, city_turn: 0x10026440, path: 0x10194360, valid: 0x1007a320, cost: 0x10079f40, domain: 0x101955e0, groups: 0x10061720, sight: 0x101220d0, player_groups: 0x10144760, plot_groups: 0x10186fc0, help1: 0x100bbc40, help2: 0x100b88a0 },
    // cvgamecoredll.dll@the road to war
    Lib { base: 0x13300000, update: 0x13376e00, moves: 0x133642e0, war: 0x13364210, timers: 0x13364450, turn_timer: 0x1336a020, verify: 0x1345c970, verify_ret: 0x1337714d, dirty: 0x70, do_turn: 0x13376830, init_core: 0x13360b50, mp_option: 0x1341d240, alive: 0x1342b050, active: 0x1342b070, auto: 0x1342b0b0, human: 0x1342ad80, busy: 0x13441380, ready: 0x13441270, set_auto: 0x1345c580, first: 0x1343cca0, mission: 0x1349d550, next: 0x134386c0, players: 0x25, player: 0x133043c0, gc: 0x13302140, control: 0x13360ab0, net: 0x13362b30, count: 0x13360a30, turn: 0x13362c10, f_path: 0x1342adc0, f_step: 0x1342ade0, f_route: 0x13360cb0, f_border: 0x133e0580, f_area: 0x133e0590, f_plotgroup: 0x133e05a0, group: 0x1349de10, assign: 0x13377330, units: 0x13468ba0, site_human: 0x13468c85, site_computer: 0x13468dbe, head: 0x13431b00, by_id: 0x1342bd50, next_node: 0x13431af0, player_turn: 0x1345ba70, turn_units: 0x13440640, city_turn: 0x13326a00, path: 0x13497550, valid: 0x1337b460, cost: 0x1337b070, domain: 0x13498970, groups: 0x13361e00, sight: 0x13423960, player_groups: 0x134463f0, plot_groups: 0x13489d90, help1: 0x133bccc0, help2: 0x133b9930 },
    // cvgamecoredll.dll@rhye's and fall of civilization
    Lib { base: 0x13800000, update: 0x13878de0, moves: 0x13865f20, war: 0x13865e50, timers: 0x13866090, turn_timer: 0x1386c100, verify: 0x13961c40, verify_ret: 0x1387912d, dirty: 0x64, do_turn: 0x13878760, init_core: 0x13808e90, mp_option: 0x1391fe60, alive: 0x1392e460, active: 0x1392e480, auto: 0x1392e4c0, human: 0x13930f30, busy: 0x13947370, ready: 0x13947260, set_auto: 0x13961840, first: 0x13942a00, mission: 0x139a29f0, next: 0x1393d110, players: 0x20, player: 0x13964f10, gc: 0x13802130, control: 0x13808e30, net: 0x13864780, count: 0x139970b0, turn: 0x13864860, f_path: 0x13808f50, f_step: 0x139b9f00, f_route: 0x139b9f10, f_border: 0x1392df30, f_area: 0x1392df40, f_plotgroup: 0x1392df50, group: 0x139a32f0, assign: 0x13879440, units: 0x1396e220, site_human: 0x1396e305, site_computer: 0x1396e43e, head: 0x13935c80, by_id: 0x1392f180, next_node: 0x13935c70, player_turn: 0x13960db0, turn_units: 0x13946630, city_turn: 0x13826950, path: 0x1399d680, valid: 0x1387d580, cost: 0x1387d190, domain: 0x1399e950, groups: 0x13863a30, sight: 0x13926530, player_groups: 0x1394c3d0, plot_groups: 0x1398ff10, help1: 0x138c0620, help2: 0x138bd750 },
];
pub static PAUSES: [&[u32]; 3] = [
    // cvgamecoredll.dll
    &[0x10026440, 0x10038220, 0x10039820, 0x1005df60, 0x1005df70, 0x10063210, 0x10063540, 0x10064560, 0x10068670, 0x10068a70, 0x10068e60, 0x1006a460, 0x1006ba00, 0x10072b10, 0x100738e0, 0x10076520, 0x100768d0, 0x10121e90, 0x1012c590, 0x1014f970, 0x1015b6d0, 0x10165330, 0x101680d0, 0x101735d0, 0x10175160, 0x1017d8b0, 0x1018dc70, 0x1019edb0, 0x101a11e0],
    // cvgamecoredll.dll@the road to war
    &[0x13326a00, 0x13338910, 0x13339f70, 0x1335e610, 0x1335e620, 0x133638f0, 0x13363c20, 0x13364c70, 0x13369320, 0x13369720, 0x13369b10, 0x1336b0a0, 0x1336c7f0, 0x13373960, 0x13374740, 0x13377600, 0x133779b0, 0x13423720, 0x1342e170, 0x13451610, 0x1345e080, 0x13467d30, 0x1346ab10, 0x134762b0, 0x13477eb0, 0x13480710, 0x13490cb0, 0x134a2f00, 0x134a52e0],
    // cvgamecoredll.dll@rhye's and fall of civilization
    &[0x13826950, 0x13839b30, 0x1383b150, 0x138604d0, 0x138604e0, 0x13865530, 0x13865860, 0x13866fd0, 0x1386bc00, 0x1386c000, 0x1386da70, 0x1386f060, 0x13875a40, 0x138767b0, 0x13879710, 0x13879ac0, 0x139262f0, 0x13931780, 0x13946c60, 0x13958e20, 0x139633f0, 0x1396d340, 0x13970540, 0x1397be40, 0x1397d880, 0x13986610, 0x13996eb0, 0x139a8040, 0x139ab1a0],
];
/// The function, and the return address with which it counts.
pub static FROM: [&[(u32, u32)]; 3] = [
    // cvgamecoredll.dll
    &[(0x10035070, 0x1015b6eb), (0x100269e0, 0x1015b71b), (0x10147ad0, 0x10158d78)],
    // cvgamecoredll.dll@the road to war
    &[(0x133357f0, 0x1345e09b), (0x13326f90, 0x1345e0cb), (0x13449760, 0x1345b628), (0x134900f0, 0x13364f20), (0x134900f0, 0x133650b3)],
    // cvgamecoredll.dll@rhye's and fall of civilization
    &[(0x13836ab0, 0x1396340b), (0x13826ef0, 0x1396343b), (0x1394f600, 0x13960968)],
];
/// Return addresses with which `plot_groups` may be interrupted.
pub static NETS: [&[u32]; 3] = [
    // cvgamecoredll.dll
    &[0x10189c2b, 0x10189a65, 0x1018bc77],
    // cvgamecoredll.dll@the road to war
    &[0x1348cacb, 0x1348c906, 0x1348eb47, 0x13490196],
    // cvgamecoredll.dll@rhye's and fall of civilization
    &[0x13992bdb, 0x13992a15, 0x13994d37],
];
