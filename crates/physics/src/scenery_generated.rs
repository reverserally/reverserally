// Offline specialized direct scenery formulas. No executable/runtime interpreter.
// Source executable SHA256: 868175b2cc2461ee0fe4d7b599eabfd94581d6dd54ea75a47f89f41617e82391
#![allow(
    unused_assignments,
    unused_variables,
    unused_parens,
    unused_imports,
    clippy::all
)]
use super::{Primitive, Terrain, V3, VisualRandom as RandomState};
use crate::physics::math::{cos, sin, sqrt};

pub fn kind_1(
    kind: u8,
    terrain: &Terrain,
    origin: V3,
    axis: V3,
    water: f32,
    rng: &mut RandomState,
    out: &mut Vec<Primitive>,
) {
    let mut t1: f32 = 0.0;
    let mut t3: f32 = 0.0;
    let mut t4: f32 = 0.0;
    let mut t6: f32 = 0.0;
    let mut t7: f32 = 0.0;
    let mut t9: f32 = 0.0;
    let mut t10: f32 = 0.0;
    let mut t12: f32 = 0.0;
    let mut t13: f32 = 0.0;
    let mut t14: f32 = 0.0;
    let mut t15: f32 = 0.0;
    let mut t16: f32 = 0.0;
    let mut t17: f32 = 0.0;
    let mut t18: f32 = 0.0;
    let mut t19: f32 = 0.0;
    let mut t20: f32 = 0.0;
    let mut t21: f32 = 0.0;
    let mut t22: f32 = 0.0;
    let mut t23: f32 = 0.0;
    let mut t24: f32 = 0.0;
    let mut t25: f32 = 0.0;
    let mut t26: f32 = 0.0;
    let mut t27: f32 = 0.0;
    let mut t28: f32 = 0.0;
    let mut t29: f32 = 0.0;
    let mut t30: f32 = 0.0;
    let mut t31: f32 = 0.0;
    let mut t32: f32 = 0.0;
    let mut t33: f32 = 0.0;
    let mut t34: f32 = 0.0;
    let mut t35: f32 = 0.0;
    let mut t36: f32 = 0.0;
    let mut t37: f32 = 0.0;
    let mut t38: f32 = 0.0;
    let mut t39: f32 = 0.0;
    let mut t40: f32 = 0.0;
    let mut t41: f32 = 0.0;
    let mut t42: f32 = 0.0;
    let mut t43: f32 = 0.0;
    let mut t44: f32 = 0.0;
    let mut t45: f32 = 0.0;
    let mut t46: f32 = 0.0;
    let mut t47: f32 = 0.0;
    let mut t48: f32 = 0.0;
    let mut t49: f32 = 0.0;
    let mut t50: f32 = 0.0;
    let mut t51: f32 = 0.0;
    let mut t52: f32 = 0.0;
    let mut t53: f32 = 0.0;
    let mut t54: f32 = 0.0;
    let mut t55: f32 = 0.0;
    let mut t56: f32 = 0.0;
    let mut t57: f32 = 0.0;
    let mut t58: f32 = 0.0;
    let mut t59: f32 = 0.0;
    let mut t60: f32 = 0.0;
    let mut t61: f32 = 0.0;
    let mut t62: f32 = 0.0;
    let mut t63: f32 = 0.0;
    let mut t64: f32 = 0.0;
    let mut t65: f32 = 0.0;
    let mut t66: f32 = 0.0;
    let mut t67: f32 = 0.0;
    let mut t68: f32 = 0.0;
    let mut t69: f32 = 0.0;
    let mut t70: f32 = 0.0;
    let mut t71: f32 = 0.0;
    let mut t72: f32 = 0.0;
    t1 = (axis[0] * 3.0_f32);
    t3 = (axis[2] * 3.0_f32);
    t4 = (t1 + origin[0]);
    t6 = (t3 + origin[2]);
    t7 = (axis[0] * 3.0_f32);
    t9 = (axis[2] * 3.0_f32);
    t10 = (origin[0] - t7);
    t12 = (origin[2] - t9);
    t13 = terrain.height(t4, t6);
    t14 = terrain.height(t10, t12);
    t15 = (t13 - t14);
    t16 = (t15 / 3.0_f32);
    t17 = (t16 * 0.5_f32);
    t18 = (axis[0] * axis[0]);
    t19 = (t17 * t17);
    t20 = (axis[2] * axis[2]);
    t21 = (t18 + t19);
    t22 = (t21 + t20);
    t23 = sqrt(t22);
    t24 = (t23 + 0.0010000000474974513_f32);
    t25 = (axis[0] / t24);
    t26 = (t17 / t24);
    t27 = (axis[2] / t24);
    t28 = (t14 + t13);
    t29 = (t28 * 0.5_f32);
    t30 = (t26 * 0.0_f32);
    t31 = (t25 * 1.0_f32);
    t32 = (t30 - t31);
    t33 = (0.0_f32 * t25);
    t34 = (t27 * 0.0_f32);
    t35 = (t27 * 1.0_f32);
    t36 = (0.0_f32 * t26);
    t37 = (t33 - t34);
    t38 = (t35 - t36);
    t39 = (t38 * t38);
    t40 = (t37 * t37);
    t41 = (t40 + t39);
    t42 = (t32 * t32);
    t43 = (t41 + t42);
    t44 = sqrt(t43);
    t45 = (t44 + 0.0010000000474974513_f32);
    t46 = (t38 / t45);
    t47 = (t37 / t45);
    t48 = (t32 / t45);
    t49 = (t46 * t26);
    t50 = (t47 * t25);
    t51 = (t46 * t27);
    t52 = (t47 * t27);
    t53 = (t50 - t49);
    t54 = (t48 * t26);
    t55 = (t48 * t25);
    t56 = (t54 - t52);
    t57 = (t51 - t55);
    t58 = (t25 * 3.0_f32);
    t59 = (t26 * 3.0_f32);
    t60 = (t27 * 3.0_f32);
    t61 = (t56 * 0.6000000238418579_f32);
    t62 = (t57 * 0.6000000238418579_f32);
    t63 = (t53 * 0.6000000238418579_f32);
    t64 = (t46 * 0.4000000059604645_f32);
    t65 = (t47 * 0.4000000059604645_f32);
    t66 = (t48 * 0.4000000059604645_f32);
    t67 = (t56 * 0.6000000238418579_f32);
    t68 = (t57 * 0.6000000238418579_f32);
    t69 = (t53 * 0.6000000238418579_f32);
    t70 = (t67 + origin[0]);
    t71 = (t68 + t29);
    t72 = (t69 + origin[2]);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 144,
        points: vec![
            [t70, t71, t72],
            [t64, t65, t66],
            [t61, t62, t63],
            [t58, t59, t60],
        ],
    });
}

pub fn kind_2(
    kind: u8,
    terrain: &Terrain,
    origin: V3,
    axis: V3,
    water: f32,
    rng: &mut RandomState,
    out: &mut Vec<Primitive>,
) {
    let mut t73: f32 = 0.0;
    let mut t75: f32 = 0.0;
    let mut t76: f32 = 0.0;
    let mut t78: f32 = 0.0;
    let mut t79: f32 = 0.0;
    let mut t81: f32 = 0.0;
    let mut t82: f32 = 0.0;
    let mut t84: f32 = 0.0;
    let mut t85: f32 = 0.0;
    let mut t86: f32 = 0.0;
    let mut t87: f32 = 0.0;
    let mut t88: f32 = 0.0;
    let mut t89: f32 = 0.0;
    let mut t90: f32 = 0.0;
    let mut t91: f32 = 0.0;
    let mut t92: f32 = 0.0;
    let mut t93: f32 = 0.0;
    let mut t94: f32 = 0.0;
    let mut t95: f32 = 0.0;
    let mut t96: f32 = 0.0;
    let mut t97: f32 = 0.0;
    let mut t98: f32 = 0.0;
    let mut t99: f32 = 0.0;
    let mut t100: f32 = 0.0;
    let mut t101: f32 = 0.0;
    let mut t102: f32 = 0.0;
    let mut t103: f32 = 0.0;
    let mut t104: f32 = 0.0;
    let mut t105: f32 = 0.0;
    let mut t106: f32 = 0.0;
    let mut t107: f32 = 0.0;
    let mut t108: f32 = 0.0;
    let mut t109: f32 = 0.0;
    let mut t110: f32 = 0.0;
    let mut t111: f32 = 0.0;
    let mut t112: f32 = 0.0;
    let mut t113: f32 = 0.0;
    let mut t114: f32 = 0.0;
    let mut t115: f32 = 0.0;
    let mut t116: f32 = 0.0;
    let mut t117: f32 = 0.0;
    let mut t118: f32 = 0.0;
    let mut t119: f32 = 0.0;
    let mut t120: f32 = 0.0;
    let mut t121: f32 = 0.0;
    let mut t122: f32 = 0.0;
    let mut t123: f32 = 0.0;
    let mut t124: f32 = 0.0;
    let mut t125: f32 = 0.0;
    let mut t126: f32 = 0.0;
    let mut t127: f32 = 0.0;
    let mut t128: f32 = 0.0;
    let mut t129: f32 = 0.0;
    let mut t130: f32 = 0.0;
    let mut t131: f32 = 0.0;
    let mut t132: f32 = 0.0;
    let mut t133: f32 = 0.0;
    let mut t134: f32 = 0.0;
    let mut t135: f32 = 0.0;
    let mut t136: f32 = 0.0;
    let mut t137: f32 = 0.0;
    let mut t138: f32 = 0.0;
    let mut t139: f32 = 0.0;
    let mut t140: f32 = 0.0;
    let mut t141: f32 = 0.0;
    let mut t142: f32 = 0.0;
    let mut t143: f32 = 0.0;
    let mut t144: f32 = 0.0;
    t73 = (axis[0] * 3.0_f32);
    t75 = (axis[2] * 3.0_f32);
    t76 = (t73 + origin[0]);
    t78 = (t75 + origin[2]);
    t79 = (axis[0] * 3.0_f32);
    t81 = (axis[2] * 3.0_f32);
    t82 = (origin[0] - t79);
    t84 = (origin[2] - t81);
    t85 = terrain.height(t76, t78);
    t86 = terrain.height(t82, t84);
    t87 = (t85 - t86);
    t88 = (t87 / 3.0_f32);
    t89 = (t88 * 0.5_f32);
    t90 = (axis[0] * axis[0]);
    t91 = (t89 * t89);
    t92 = (axis[2] * axis[2]);
    t93 = (t90 + t91);
    t94 = (t93 + t92);
    t95 = sqrt(t94);
    t96 = (t95 + 0.0010000000474974513_f32);
    t97 = (axis[0] / t96);
    t98 = (t89 / t96);
    t99 = (axis[2] / t96);
    t100 = (t86 + t85);
    t101 = (t100 * 0.5_f32);
    t102 = (t98 * 0.0_f32);
    t103 = (t97 * 1.0_f32);
    t104 = (t102 - t103);
    t105 = (0.0_f32 * t97);
    t106 = (t99 * 0.0_f32);
    t107 = (t99 * 1.0_f32);
    t108 = (0.0_f32 * t98);
    t109 = (t105 - t106);
    t110 = (t107 - t108);
    t111 = (t110 * t110);
    t112 = (t109 * t109);
    t113 = (t112 + t111);
    t114 = (t104 * t104);
    t115 = (t113 + t114);
    t116 = sqrt(t115);
    t117 = (t116 + 0.0010000000474974513_f32);
    t118 = (t110 / t117);
    t119 = (t109 / t117);
    t120 = (t104 / t117);
    t121 = (t118 * t98);
    t122 = (t119 * t97);
    t123 = (t118 * t99);
    t124 = (t119 * t99);
    t125 = (t122 - t121);
    t126 = (t120 * t98);
    t127 = (t120 * t97);
    t128 = (t126 - t124);
    t129 = (t123 - t127);
    t130 = (t97 * 3.0_f32);
    t131 = (t98 * 3.0_f32);
    t132 = (t99 * 3.0_f32);
    t133 = (t128 * 0.6000000238418579_f32);
    t134 = (t129 * 0.6000000238418579_f32);
    t135 = (t125 * 0.6000000238418579_f32);
    t136 = (t118 * 0.800000011920929_f32);
    t137 = (t119 * 0.800000011920929_f32);
    t138 = (t120 * 0.800000011920929_f32);
    t139 = (t128 * 0.6000000238418579_f32);
    t140 = (t129 * 0.6000000238418579_f32);
    t141 = (t125 * 0.6000000238418579_f32);
    t142 = (t139 + origin[0]);
    t143 = (t140 + t101);
    t144 = (t141 + origin[2]);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 148,
        points: vec![
            [t142, t143, t144],
            [t136, t137, t138],
            [t133, t134, t135],
            [t130, t131, t132],
        ],
    });
}

pub fn kind_3(
    kind: u8,
    terrain: &Terrain,
    origin: V3,
    axis: V3,
    water: f32,
    rng: &mut RandomState,
    out: &mut Vec<Primitive>,
) {
    let mut t145: f32 = 0.0;
    let mut t147: f32 = 0.0;
    let mut t148: f32 = 0.0;
    let mut t150: f32 = 0.0;
    let mut t151: f32 = 0.0;
    let mut t153: f32 = 0.0;
    let mut t154: f32 = 0.0;
    let mut t156: f32 = 0.0;
    let mut t157: f32 = 0.0;
    let mut t158: f32 = 0.0;
    let mut t159: f32 = 0.0;
    let mut t160: f32 = 0.0;
    let mut t161: f32 = 0.0;
    let mut t162: f32 = 0.0;
    let mut t163: f32 = 0.0;
    let mut t164: f32 = 0.0;
    let mut t165: f32 = 0.0;
    let mut t166: f32 = 0.0;
    let mut t167: f32 = 0.0;
    let mut t168: f32 = 0.0;
    let mut t169: f32 = 0.0;
    let mut t170: f32 = 0.0;
    let mut t171: f32 = 0.0;
    let mut t172: f32 = 0.0;
    let mut t173: f32 = 0.0;
    let mut t174: f32 = 0.0;
    let mut t175: f32 = 0.0;
    let mut t176: f32 = 0.0;
    let mut t177: f32 = 0.0;
    let mut t178: f32 = 0.0;
    let mut t179: f32 = 0.0;
    let mut t180: f32 = 0.0;
    let mut t181: f32 = 0.0;
    let mut t182: f32 = 0.0;
    let mut t183: f32 = 0.0;
    let mut t184: f32 = 0.0;
    let mut t185: f32 = 0.0;
    let mut t186: f32 = 0.0;
    let mut t187: f32 = 0.0;
    let mut t188: f32 = 0.0;
    let mut t189: f32 = 0.0;
    let mut t190: f32 = 0.0;
    let mut t191: f32 = 0.0;
    let mut t192: f32 = 0.0;
    let mut t193: f32 = 0.0;
    let mut t194: f32 = 0.0;
    let mut t195: f32 = 0.0;
    let mut t196: f32 = 0.0;
    let mut t197: f32 = 0.0;
    let mut t198: f32 = 0.0;
    let mut t199: f32 = 0.0;
    let mut t200: f32 = 0.0;
    let mut t201: f32 = 0.0;
    let mut t202: f32 = 0.0;
    let mut t203: f32 = 0.0;
    let mut t204: f32 = 0.0;
    let mut t205: f32 = 0.0;
    let mut t206: f32 = 0.0;
    let mut t207: f32 = 0.0;
    let mut t208: f32 = 0.0;
    let mut t209: f32 = 0.0;
    let mut t210: f32 = 0.0;
    let mut t211: f32 = 0.0;
    let mut t212: f32 = 0.0;
    let mut t213: f32 = 0.0;
    let mut t214: f32 = 0.0;
    let mut t215: f32 = 0.0;
    let mut t216: f32 = 0.0;
    t145 = (axis[0] * 2.0_f32);
    t147 = (axis[2] * 2.0_f32);
    t148 = (t145 + origin[0]);
    t150 = (t147 + origin[2]);
    t151 = (axis[0] * 2.0_f32);
    t153 = (axis[2] * 2.0_f32);
    t154 = (origin[0] - t151);
    t156 = (origin[2] - t153);
    t157 = terrain.height(t148, t150);
    t158 = terrain.height(t154, t156);
    t159 = (t157 - t158);
    t160 = (t159 / 2.0_f32);
    t161 = (t160 * 0.5_f32);
    t162 = (axis[0] * axis[0]);
    t163 = (t161 * t161);
    t164 = (axis[2] * axis[2]);
    t165 = (t162 + t163);
    t166 = (t165 + t164);
    t167 = sqrt(t166);
    t168 = (t167 + 0.0010000000474974513_f32);
    t169 = (axis[0] / t168);
    t170 = (t161 / t168);
    t171 = (axis[2] / t168);
    t172 = (t158 + t157);
    t173 = (t172 * 0.5_f32);
    t174 = (t170 * 0.0_f32);
    t175 = (t169 * 1.0_f32);
    t176 = (t174 - t175);
    t177 = (0.0_f32 * t169);
    t178 = (t171 * 0.0_f32);
    t179 = (t171 * 1.0_f32);
    t180 = (0.0_f32 * t170);
    t181 = (t177 - t178);
    t182 = (t179 - t180);
    t183 = (t182 * t182);
    t184 = (t181 * t181);
    t185 = (t184 + t183);
    t186 = (t176 * t176);
    t187 = (t185 + t186);
    t188 = sqrt(t187);
    t189 = (t188 + 0.0010000000474974513_f32);
    t190 = (t182 / t189);
    t191 = (t181 / t189);
    t192 = (t176 / t189);
    t193 = (t190 * t170);
    t194 = (t191 * t169);
    t195 = (t190 * t171);
    t196 = (t191 * t171);
    t197 = (t194 - t193);
    t198 = (t192 * t170);
    t199 = (t192 * t169);
    t200 = (t198 - t196);
    t201 = (t195 - t199);
    t202 = (t169 * 2.0_f32);
    t203 = (t170 * 2.0_f32);
    t204 = (t171 * 2.0_f32);
    t205 = (t200 * 0.6000000238418579_f32);
    t206 = (t201 * 0.6000000238418579_f32);
    t207 = (t197 * 0.6000000238418579_f32);
    t208 = (t190 * 0.800000011920929_f32);
    t209 = (t191 * 0.800000011920929_f32);
    t210 = (t192 * 0.800000011920929_f32);
    t211 = (t200 * 0.6000000238418579_f32);
    t212 = (t201 * 0.6000000238418579_f32);
    t213 = (t197 * 0.6000000238418579_f32);
    t214 = (t211 + origin[0]);
    t215 = (t212 + t173);
    t216 = (t213 + origin[2]);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 152,
        points: vec![
            [t214, t215, t216],
            [t208, t209, t210],
            [t205, t206, t207],
            [t202, t203, t204],
        ],
    });
}

pub fn kind_4(
    kind: u8,
    terrain: &Terrain,
    origin: V3,
    axis: V3,
    water: f32,
    rng: &mut RandomState,
    out: &mut Vec<Primitive>,
) {
    let mut t217: f32 = 0.0;
    let mut t218: f32 = 0.0;
    let mut t219: f32 = 0.0;
    let mut t220: f32 = 0.0;
    let mut t221: f32 = 0.0;
    let mut t222: f32 = 0.0;
    let mut t223: f32 = 0.0;
    let mut t224: f32 = 0.0;
    let mut t225: f32 = 0.0;
    let mut t226: f32 = 0.0;
    let mut t227: f32 = 0.0;
    let mut t228: f32 = 0.0;
    let mut t229: f32 = 0.0;
    let mut t230: f32 = 0.0;
    let mut t231: f32 = 0.0;
    let mut t232: f32 = 0.0;
    let mut t233: f32 = 0.0;
    let mut t234: f32 = 0.0;
    let mut t235: f32 = 0.0;
    let mut t236: f32 = 0.0;
    let mut t237: f32 = 0.0;
    let mut t238: f32 = 0.0;
    let mut t239: f32 = 0.0;
    let mut t240: f32 = 0.0;
    let mut t241: f32 = 0.0;
    let mut t242: f32 = 0.0;
    let mut t243: f32 = 0.0;
    let mut t244: f32 = 0.0;
    let mut t245: f32 = 0.0;
    let mut t246: f32 = 0.0;
    let mut t247: f32 = 0.0;
    let mut t248: f32 = 0.0;
    let mut t249: f32 = 0.0;
    let mut t250: f32 = 0.0;
    let mut t251: f32 = 0.0;
    let mut t252: f32 = 0.0;
    let mut t253: f32 = 0.0;
    let mut t254: f32 = 0.0;
    let mut t255: f32 = 0.0;
    let mut t256: f32 = 0.0;
    let mut t257: f32 = 0.0;
    let mut t258: f32 = 0.0;
    let mut t259: f32 = 0.0;
    let mut t260: f32 = 0.0;
    let mut t261: f32 = 0.0;
    let mut t262: f32 = 0.0;
    let mut t263: f32 = 0.0;
    let mut t264: f32 = 0.0;
    let mut t265: f32 = 0.0;
    let mut t266: f32 = 0.0;
    let mut t267: f32 = 0.0;
    let mut t268: f32 = 0.0;
    let mut t269: f32 = 0.0;
    let mut t270: f32 = 0.0;
    let mut t271: f32 = 0.0;
    let mut t272: f32 = 0.0;
    let mut t273: f32 = 0.0;
    let mut t274: f32 = 0.0;
    let mut t275: f32 = 0.0;
    let mut t276: bool = false;
    let mut t301: f32 = 0.0;
    let mut t302: f32 = 0.0;
    let mut t303: f32 = 0.0;
    let mut t304: f32 = 0.0;
    let mut t305: f32 = 0.0;
    let mut t306: f32 = 0.0;
    let mut t307: f32 = 0.0;
    let mut t308: f32 = 0.0;
    let mut t309: bool = false;
    let mut t334: f32 = 0.0;
    let mut t335: f32 = 0.0;
    let mut t336: f32 = 0.0;
    let mut t337: f32 = 0.0;
    let mut t338: f32 = 0.0;
    let mut t339: f32 = 0.0;
    let mut t340: f32 = 0.0;
    let mut t341: f32 = 0.0;
    let mut t342: f32 = 0.0;
    let mut t343: f32 = 0.0;
    let mut t344: f32 = 0.0;
    let mut t345: f32 = 0.0;
    let mut t346: f32 = 0.0;
    let mut t347: f32 = 0.0;
    let mut t348: f32 = 0.0;
    let mut t349: f32 = 0.0;
    let mut t350: f32 = 0.0;
    let mut t351: f32 = 0.0;
    let mut t352: f32 = 0.0;
    let mut t353: f32 = 0.0;
    let mut t354: f32 = 0.0;
    let mut t355: f32 = 0.0;
    let mut t356: f32 = 0.0;
    let mut t357: f32 = 0.0;
    let mut t358: f32 = 0.0;
    let mut t359: f32 = 0.0;
    let mut t360: f32 = 0.0;
    let mut t361: f32 = 0.0;
    let mut t362: f32 = 0.0;
    let mut t363: f32 = 0.0;
    let mut t364: f32 = 0.0;
    let mut t365: f32 = 0.0;
    let mut t366: f32 = 0.0;
    let mut t367: f32 = 0.0;
    let mut t368: f32 = 0.0;
    let mut t369: f32 = 0.0;
    let mut t370: f32 = 0.0;
    let mut t371: f32 = 0.0;
    let mut t372: f32 = 0.0;
    let mut t373: f32 = 0.0;
    let mut t374: f32 = 0.0;
    let mut t375: f32 = 0.0;
    let mut t376: f32 = 0.0;
    let mut t377: f32 = 0.0;
    let mut t378: f32 = 0.0;
    let mut t379: f32 = 0.0;
    let mut t380: f32 = 0.0;
    let mut t381: f32 = 0.0;
    let mut t382: f32 = 0.0;
    let mut t383: f32 = 0.0;
    let mut t384: f32 = 0.0;
    let mut t385: f32 = 0.0;
    let mut t386: f32 = 0.0;
    let mut t387: f32 = 0.0;
    let mut t388: f32 = 0.0;
    let mut t389: f32 = 0.0;
    let mut t390: f32 = 0.0;
    let mut t391: f32 = 0.0;
    let mut t392: f32 = 0.0;
    let mut t393: f32 = 0.0;
    let mut t394: f32 = 0.0;
    let mut t395: f32 = 0.0;
    let mut t396: f32 = 0.0;
    let mut t397: f32 = 0.0;
    let mut t398: f32 = 0.0;
    let mut t399: f32 = 0.0;
    let mut t400: f32 = 0.0;
    let mut t401: f32 = 0.0;
    let mut t402: f32 = 0.0;
    let mut t403: f32 = 0.0;
    let mut t404: f32 = 0.0;
    let mut t405: f32 = 0.0;
    let mut t406: f32 = 0.0;
    let mut t407: f32 = 0.0;
    let mut t408: f32 = 0.0;
    let mut t409: f32 = 0.0;
    let mut t410: f32 = 0.0;
    let mut t411: f32 = 0.0;
    let mut t412: f32 = 0.0;
    let mut t413: f32 = 0.0;
    let mut t414: f32 = 0.0;
    let mut t415: f32 = 0.0;
    let mut t416: f32 = 0.0;
    let mut t417: f32 = 0.0;
    let mut t418: f32 = 0.0;
    let mut t419: f32 = 0.0;
    let mut t420: f32 = 0.0;
    let mut t421: f32 = 0.0;
    let mut t422: f32 = 0.0;
    let mut t423: f32 = 0.0;
    let mut t424: f32 = 0.0;
    let mut t425: f32 = 0.0;
    let mut t426: f32 = 0.0;
    let mut t427: f32 = 0.0;
    let mut t428: f32 = 0.0;
    let mut t429: f32 = 0.0;
    let mut t430: f32 = 0.0;
    let mut t431: f32 = 0.0;
    let mut t432: bool = false;
    let mut t457: f32 = 0.0;
    let mut t458: f32 = 0.0;
    let mut t459: f32 = 0.0;
    let mut t460: f32 = 0.0;
    let mut t461: f32 = 0.0;
    let mut t462: f32 = 0.0;
    let mut t463: f32 = 0.0;
    let mut t464: f32 = 0.0;
    let mut t465: bool = false;
    let mut t490: f32 = 0.0;
    let mut t491: f32 = 0.0;
    let mut t492: f32 = 0.0;
    let mut t493: f32 = 0.0;
    let mut t494: f32 = 0.0;
    let mut t495: f32 = 0.0;
    let mut t496: f32 = 0.0;
    let mut t497: f32 = 0.0;
    let mut t498: bool = false;
    let mut t523: f32 = 0.0;
    let mut t524: f32 = 0.0;
    let mut t525: f32 = 0.0;
    let mut t526: f32 = 0.0;
    let mut t527: f32 = 0.0;
    let mut t528: f32 = 0.0;
    let mut t529: f32 = 0.0;
    let mut t530: f32 = 0.0;
    let mut t531: bool = false;
    let mut t556: f32 = 0.0;
    let mut t557: f32 = 0.0;
    let mut t558: f32 = 0.0;
    let mut t559: f32 = 0.0;
    let mut t560: f32 = 0.0;
    let mut t561: f32 = 0.0;
    let mut t562: f32 = 0.0;
    let mut t563: f32 = 0.0;
    let mut t564: bool = false;
    let mut t589: f32 = 0.0;
    let mut t590: f32 = 0.0;
    let mut t591: f32 = 0.0;
    let mut t592: f32 = 0.0;
    let mut t593: f32 = 0.0;
    let mut t594: f32 = 0.0;
    let mut t595: f32 = 0.0;
    let mut t596: f32 = 0.0;
    let mut t597: bool = false;
    let mut t622: f32 = 0.0;
    let mut t623: f32 = 0.0;
    let mut t624: f32 = 0.0;
    let mut t625: f32 = 0.0;
    let mut t626: f32 = 0.0;
    let mut t627: f32 = 0.0;
    let mut t628: f32 = 0.0;
    let mut t629: f32 = 0.0;
    let mut t630: bool = false;
    let mut t655: f32 = 0.0;
    let mut t656: f32 = 0.0;
    let mut t657: f32 = 0.0;
    let mut t658: f32 = 0.0;
    let mut t659: f32 = 0.0;
    let mut t660: f32 = 0.0;
    let mut t661: f32 = 0.0;
    let mut t662: f32 = 0.0;
    let mut t663: bool = false;
    let mut t688: f32 = 0.0;
    let mut t689: f32 = 0.0;
    let mut t690: f32 = 0.0;
    let mut t691: f32 = 0.0;
    let mut t692: f32 = 0.0;
    let mut t693: f32 = 0.0;
    let mut t694: f32 = 0.0;
    let mut t695: f32 = 0.0;
    let mut t696: bool = false;
    let mut t721: f32 = 0.0;
    let mut t722: f32 = 0.0;
    let mut t723: f32 = 0.0;
    let mut t724: f32 = 0.0;
    let mut t725: f32 = 0.0;
    let mut t726: f32 = 0.0;
    let mut t727: f32 = 0.0;
    let mut t728: f32 = 0.0;
    let mut t729: bool = false;
    let mut t754: f32 = 0.0;
    let mut t755: f32 = 0.0;
    let mut t756: f32 = 0.0;
    let mut t757: f32 = 0.0;
    let mut t758: f32 = 0.0;
    let mut t759: f32 = 0.0;
    let mut t760: f32 = 0.0;
    let mut t761: f32 = 0.0;
    let mut t762: bool = false;
    let mut t787: f32 = 0.0;
    let mut t788: f32 = 0.0;
    let mut t789: f32 = 0.0;
    let mut t790: f32 = 0.0;
    let mut t791: f32 = 0.0;
    let mut t792: f32 = 0.0;
    let mut t793: f32 = 0.0;
    let mut t794: f32 = 0.0;
    let mut t795: bool = false;
    t217 = terrain.height(origin[0], origin[2]);
    t218 = (axis[0] * 1.0_f32);
    t219 = (axis[1] * 0.0_f32);
    t220 = (0.0_f32 * axis[0]);
    t221 = (0.0_f32 * axis[1]);
    t222 = (t219 - t218);
    t223 = (axis[2] * 1.0_f32);
    t224 = (axis[2] * 0.0_f32);
    t225 = (t223 - t221);
    t226 = (t220 - t224);
    t227 = (t225 * t225);
    t228 = (t226 * t226);
    t229 = (t228 + t227);
    t230 = (t222 * t222);
    t231 = (t229 + t230);
    t232 = sqrt(t231);
    t233 = (t232 + 0.0010000000474974513_f32);
    t234 = (t225 / t233);
    t235 = (t226 / t233);
    t236 = (t222 / t233);
    t237 = (t235 * axis[0]);
    t238 = (t234 * axis[1]);
    t239 = (t234 * axis[2]);
    t240 = (t235 * axis[2]);
    t241 = (t237 - t238);
    t242 = (t236 * axis[1]);
    t243 = (t236 * axis[0]);
    t244 = (t242 - t240);
    t245 = (t239 - t243);
    t246 = (axis[0] * 0.30000001192092896_f32);
    t247 = (axis[1] * 0.30000001192092896_f32);
    t248 = (axis[2] * 0.30000001192092896_f32);
    t249 = (t244 * 6.0_f32);
    t250 = (t245 * 6.0_f32);
    t251 = (t241 * 6.0_f32);
    t252 = (t234 * 0.30000001192092896_f32);
    t253 = (t235 * 0.30000001192092896_f32);
    t254 = (t236 * 0.30000001192092896_f32);
    t255 = (t244 * 5.0_f32);
    t256 = (t245 * 5.0_f32);
    t257 = (t241 * 5.0_f32);
    t258 = (t255 + origin[0]);
    t259 = (t256 + t217);
    t260 = (t257 + origin[2]);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 164,
        points: vec![
            [t258, t259, t260],
            [t252, t253, t254],
            [t249, t250, t251],
            [t246, t247, t248],
        ],
    });
    t261 = (t244 * 12.0_f32);
    t262 = (t245 * 12.0_f32);
    t263 = (t241 * 12.0_f32);
    t264 = (t261 + origin[0]);
    t265 = (t262 + t217);
    t266 = (t263 + origin[2]);
    t267 = terrain.height(t264, t266);
    t268 = (t264 - 0.0_f32);
    t269 = (t265 - 0.0_f32);
    t270 = (t266 - 0.0_f32);
    t271 = (t269 * 0.0_f32);
    t272 = (t268 * 0.0_f32);
    t273 = (t272 + t271);
    t274 = (t270 * 0.0_f32);
    t275 = (t273 + t274);
    t276 = !(t275 > 9.999999747378752e-05_f32);
    if t276 {
    } else {
    }
    t301 = (t264 - 0.0_f32);
    t302 = (t267 - 0.0_f32);
    t303 = (t266 - 0.0_f32);
    t304 = (t302 * 0.0_f32);
    t305 = (t301 * 0.0_f32);
    t306 = (t305 + t304);
    t307 = (t303 * 0.0_f32);
    t308 = (t306 + t307);
    t309 = !(t308 > 9.999999747378752e-05_f32);
    if t309 {
    } else {
    }
    t334 = 0.0_f32;
    for _ in 0..15 {
        rng.cursor = rng.cursor.wrapping_add(1);
        t335 = rng.table[usize::from(rng.cursor.wrapping_add(0))];
        t336 = (t335 * 2.0_f32);
        t337 = (t336 + 2.141592502593994_f32);
        t338 = (t337 / 15.0_f32);
        t339 = (t338 + t334);
        t340 = cos(t339);
        t341 = sin(t339);
        rng.cursor = rng.cursor.wrapping_add(1);
        t342 = rng.table[usize::from(rng.cursor.wrapping_add(0))];
        t343 = (t342 * 2.4000000953674316_f32);
        t344 = (t343 - 1.2999999523162842_f32);
        t345 = sin(t344);
        t346 = (t345 * 2.200000047683716_f32);
        t347 = cos(t344);
        t348 = (t340 * 0.30000001192092896_f32);
        t349 = (t347 * 2.200000047683716_f32);
        t350 = (t341 - t348);
        t351 = (t341 * 0.30000001192092896_f32);
        t352 = (t350 * t349);
        t353 = (t351 + t340);
        t354 = (t353 * t349);
        t355 = (t244 * 12.0_f32);
        t356 = (t245 * 12.0_f32);
        t357 = (t241 * 12.0_f32);
        t358 = (t355 + origin[0]);
        t359 = (t356 + t217);
        t360 = (t357 + origin[2]);
        t361 = (t354 + t358);
        t362 = (t346 + t359);
        t363 = (t352 + t360);
        t364 = (t348 + t341);
        t365 = (t340 - t351);
        t366 = (t364 * t349);
        t367 = (t365 * t349);
        t368 = (t244 * 12.0_f32);
        t369 = (t245 * 12.0_f32);
        t370 = (t241 * 12.0_f32);
        t371 = (t368 + origin[0]);
        t372 = (t369 + t217);
        t373 = (t370 + origin[2]);
        t374 = (t367 + t371);
        t375 = (t346 + t372);
        t376 = (t366 + t373);
        t377 = (t341 * 2.0_f32);
        t378 = (t340 * 2.0_f32);
        t379 = (t377 * t349);
        t380 = (t346 * 2.0_f32);
        t381 = (t378 * t349);
        t382 = (t244 * 10.0_f32);
        t383 = (t245 * 10.0_f32);
        t384 = (t241 * 10.0_f32);
        t385 = (t382 + origin[0]);
        t386 = (t383 + t217);
        t387 = (t384 + origin[2]);
        t388 = (t381 + t385);
        t389 = (t380 + t386);
        t390 = (t379 + t387);
        t391 = (t244 * 12.0_f32);
        t392 = (t245 * 12.0_f32);
        t393 = (t241 * 12.0_f32);
        t394 = (t391 + origin[0]);
        t395 = (t392 + t217);
        t396 = (t393 + origin[2]);
        t397 = (t394 - t354);
        t398 = (t395 - t346);
        t399 = (t396 - t352);
        t400 = (t244 * 12.0_f32);
        t401 = (t245 * 12.0_f32);
        t402 = (t241 * 12.0_f32);
        t403 = (t400 + origin[0]);
        t404 = (t401 + t217);
        t405 = (t402 + origin[2]);
        t406 = (t403 - t367);
        t407 = (t404 - t346);
        t408 = (t405 - t366);
        t409 = (t244 * 10.0_f32);
        t410 = (t245 * 10.0_f32);
        t411 = (t241 * 10.0_f32);
        t412 = (t409 + origin[0]);
        t413 = (t410 + t217);
        t414 = (t411 + origin[2]);
        t415 = (t412 - t381);
        t416 = (t413 - t380);
        t417 = (t414 - t379);
        t418 = terrain.height(t361, t363);
        t419 = terrain.height(t374, t376);
        t420 = terrain.height(t388, t390);
        t421 = terrain.height(t397, t399);
        t422 = terrain.height(t406, t408);
        t423 = terrain.height(t415, t417);
        t424 = (t361 - 0.0_f32);
        t425 = (t362 - 0.0_f32);
        t426 = (t363 - 0.0_f32);
        t427 = (t425 * 0.0_f32);
        t428 = (t424 * 0.0_f32);
        t429 = (t428 + t427);
        t430 = (t426 * 0.0_f32);
        t431 = (t429 + t430);
        t432 = !(t431 > 9.999999747378752e-05_f32);
        if t432 {
        } else {
        }
        t457 = (t374 - 0.0_f32);
        t458 = (t375 - 0.0_f32);
        t459 = (t376 - 0.0_f32);
        t460 = (t458 * 0.0_f32);
        t461 = (t457 * 0.0_f32);
        t462 = (t461 + t460);
        t463 = (t459 * 0.0_f32);
        t464 = (t462 + t463);
        t465 = !(t464 > 9.999999747378752e-05_f32);
        if t465 {
        } else {
        }
        t490 = (t388 - 0.0_f32);
        t491 = (t389 - 0.0_f32);
        t492 = (t390 - 0.0_f32);
        t493 = (t491 * 0.0_f32);
        t494 = (t490 * 0.0_f32);
        t495 = (t494 + t493);
        t496 = (t492 * 0.0_f32);
        t497 = (t495 + t496);
        t498 = !(t497 > 9.999999747378752e-05_f32);
        if t498 {
        } else {
        }
        t523 = (t397 - 0.0_f32);
        t524 = (t398 - 0.0_f32);
        t525 = (t399 - 0.0_f32);
        t526 = (t524 * 0.0_f32);
        t527 = (t523 * 0.0_f32);
        t528 = (t527 + t526);
        t529 = (t525 * 0.0_f32);
        t530 = (t528 + t529);
        t531 = !(t530 > 9.999999747378752e-05_f32);
        if t531 {
        } else {
        }
        t556 = (t406 - 0.0_f32);
        t557 = (t407 - 0.0_f32);
        t558 = (t408 - 0.0_f32);
        t559 = (t557 * 0.0_f32);
        t560 = (t556 * 0.0_f32);
        t561 = (t560 + t559);
        t562 = (t558 * 0.0_f32);
        t563 = (t561 + t562);
        t564 = !(t563 > 9.999999747378752e-05_f32);
        if t564 {
        } else {
        }
        t589 = (t415 - 0.0_f32);
        t590 = (t416 - 0.0_f32);
        t591 = (t417 - 0.0_f32);
        t592 = (t590 * 0.0_f32);
        t593 = (t589 * 0.0_f32);
        t594 = (t593 + t592);
        t595 = (t591 * 0.0_f32);
        t596 = (t594 + t595);
        t597 = !(t596 > 9.999999747378752e-05_f32);
        if t597 {
        } else {
        }
        t622 = (t361 - 0.0_f32);
        t623 = (t418 - 0.0_f32);
        t624 = (t363 - 0.0_f32);
        t625 = (t623 * 0.0_f32);
        t626 = (t622 * 0.0_f32);
        t627 = (t626 + t625);
        t628 = (t624 * 0.0_f32);
        t629 = (t627 + t628);
        t630 = !(t629 > 9.999999747378752e-05_f32);
        if t630 {
        } else {
        }
        t655 = (t374 - 0.0_f32);
        t656 = (t419 - 0.0_f32);
        t657 = (t376 - 0.0_f32);
        t658 = (t656 * 0.0_f32);
        t659 = (t655 * 0.0_f32);
        t660 = (t659 + t658);
        t661 = (t657 * 0.0_f32);
        t662 = (t660 + t661);
        t663 = !(t662 > 9.999999747378752e-05_f32);
        if t663 {
        } else {
        }
        t688 = (t388 - 0.0_f32);
        t689 = (t420 - 0.0_f32);
        t690 = (t390 - 0.0_f32);
        t691 = (t689 * 0.0_f32);
        t692 = (t688 * 0.0_f32);
        t693 = (t692 + t691);
        t694 = (t690 * 0.0_f32);
        t695 = (t693 + t694);
        t696 = !(t695 > 9.999999747378752e-05_f32);
        if t696 {
        } else {
        }
        t721 = (t397 - 0.0_f32);
        t722 = (t421 - 0.0_f32);
        t723 = (t399 - 0.0_f32);
        t724 = (t722 * 0.0_f32);
        t725 = (t721 * 0.0_f32);
        t726 = (t725 + t724);
        t727 = (t723 * 0.0_f32);
        t728 = (t726 + t727);
        t729 = !(t728 > 9.999999747378752e-05_f32);
        if t729 {
        } else {
        }
        t754 = (t406 - 0.0_f32);
        t755 = (t422 - 0.0_f32);
        t756 = (t408 - 0.0_f32);
        t757 = (t755 * 0.0_f32);
        t758 = (t754 * 0.0_f32);
        t759 = (t758 + t757);
        t760 = (t756 * 0.0_f32);
        t761 = (t759 + t760);
        t762 = !(t761 > 9.999999747378752e-05_f32);
        if t762 {
        } else {
        }
        t787 = (t415 - 0.0_f32);
        t788 = (t423 - 0.0_f32);
        t789 = (t417 - 0.0_f32);
        t790 = (t788 * 0.0_f32);
        t791 = (t787 * 0.0_f32);
        t792 = (t791 + t790);
        t793 = (t789 * 0.0_f32);
        t794 = (t792 + t793);
        t795 = !(t794 > 9.999999747378752e-05_f32);
        if t795 {
        } else {
        }
        out.push(Primitive {
            kind,
            shape: "triangle".into(),
            color: 156,
            points: vec![[t457, t458, t459], [t268, t269, t270], [t424, t425, t426]],
        });
        out.push(Primitive {
            kind,
            shape: "triangle".into(),
            color: 156,
            points: vec![[t424, t425, t426], [t490, t491, t492], [t457, t458, t459]],
        });
        out.push(Primitive {
            kind,
            shape: "triangle".into(),
            color: 156,
            points: vec![[t556, t557, t558], [t268, t269, t270], [t523, t524, t525]],
        });
        out.push(Primitive {
            kind,
            shape: "triangle".into(),
            color: 156,
            points: vec![[t523, t524, t525], [t589, t590, t591], [t556, t557, t558]],
        });
        out.push(Primitive {
            kind,
            shape: "triangle".into(),
            color: 156,
            points: vec![[t424, t425, t426], [t268, t269, t270], [t457, t458, t459]],
        });
        out.push(Primitive {
            kind,
            shape: "triangle".into(),
            color: 156,
            points: vec![[t457, t458, t459], [t490, t491, t492], [t424, t425, t426]],
        });
        out.push(Primitive {
            kind,
            shape: "triangle".into(),
            color: 156,
            points: vec![[t523, t524, t525], [t268, t269, t270], [t556, t557, t558]],
        });
        out.push(Primitive {
            kind,
            shape: "triangle".into(),
            color: 156,
            points: vec![[t556, t557, t558], [t589, t590, t591], [t523, t524, t525]],
        });
        t334 = t339;
    }
}

pub fn kind_5(
    kind: u8,
    terrain: &Terrain,
    origin: V3,
    axis: V3,
    water: f32,
    rng: &mut RandomState,
    out: &mut Vec<Primitive>,
) {
    let mut t820: f32 = 0.0;
    let mut t821: f32 = 0.0;
    let mut t822: f32 = 0.0;
    let mut t823: f32 = 0.0;
    let mut t824: f32 = 0.0;
    let mut t825: f32 = 0.0;
    let mut t826: f32 = 0.0;
    let mut t827: f32 = 0.0;
    let mut t828: f32 = 0.0;
    let mut t829: f32 = 0.0;
    let mut t830: f32 = 0.0;
    let mut t831: f32 = 0.0;
    let mut t832: f32 = 0.0;
    let mut t833: f32 = 0.0;
    let mut t834: f32 = 0.0;
    let mut t835: f32 = 0.0;
    let mut t836: f32 = 0.0;
    let mut t837: f32 = 0.0;
    let mut t838: f32 = 0.0;
    let mut t839: f32 = 0.0;
    let mut t840: f32 = 0.0;
    let mut t841: f32 = 0.0;
    let mut t842: f32 = 0.0;
    let mut t843: f32 = 0.0;
    let mut t844: f32 = 0.0;
    let mut t845: f32 = 0.0;
    let mut t846: f32 = 0.0;
    let mut t847: f32 = 0.0;
    let mut t848: f32 = 0.0;
    let mut t849: f32 = 0.0;
    let mut t850: f32 = 0.0;
    let mut t851: f32 = 0.0;
    let mut t852: f32 = 0.0;
    let mut t853: f32 = 0.0;
    let mut t854: f32 = 0.0;
    let mut t855: f32 = 0.0;
    let mut t856: f32 = 0.0;
    let mut t857: f32 = 0.0;
    let mut t858: f32 = 0.0;
    let mut t859: f32 = 0.0;
    let mut t860: f32 = 0.0;
    let mut t861: f32 = 0.0;
    let mut t862: f32 = 0.0;
    let mut t863: f32 = 0.0;
    let mut t864: f32 = 0.0;
    let mut t865: f32 = 0.0;
    let mut t866: f32 = 0.0;
    let mut t867: f32 = 0.0;
    let mut t868: f32 = 0.0;
    let mut t869: f32 = 0.0;
    let mut t870: f32 = 0.0;
    let mut t871: f32 = 0.0;
    let mut t872: f32 = 0.0;
    let mut t873: f32 = 0.0;
    let mut t874: f32 = 0.0;
    let mut t875: f32 = 0.0;
    let mut t876: f32 = 0.0;
    let mut t877: bool = false;
    let mut t884: f32 = 0.0;
    let mut t885: f32 = 0.0;
    let mut t888: f32 = 0.0;
    let mut t889: f32 = 0.0;
    let mut t890: f32 = 0.0;
    let mut t891: f32 = 0.0;
    let mut t892: f32 = 0.0;
    let mut t893: f32 = 0.0;
    let mut t894: f32 = 0.0;
    let mut t895: f32 = 0.0;
    let mut t896: f32 = 0.0;
    let mut t897: f32 = 0.0;
    let mut t898: f32 = 0.0;
    let mut t899: f32 = 0.0;
    let mut t900: f32 = 0.0;
    let mut t901: f32 = 0.0;
    let mut t902: f32 = 0.0;
    let mut t903: f32 = 0.0;
    let mut t904: f32 = 0.0;
    let mut t905: f32 = 0.0;
    let mut t906: f32 = 0.0;
    let mut t907: f32 = 0.0;
    let mut t908: f32 = 0.0;
    let mut t909: f32 = 0.0;
    let mut t910: f32 = 0.0;
    let mut t911: f32 = 0.0;
    let mut t912: f32 = 0.0;
    let mut t913: f32 = 0.0;
    let mut t914: f32 = 0.0;
    let mut t915: f32 = 0.0;
    let mut t916: f32 = 0.0;
    let mut t917: f32 = 0.0;
    let mut t918: f32 = 0.0;
    let mut t919: f32 = 0.0;
    let mut t920: f32 = 0.0;
    let mut t921: f32 = 0.0;
    let mut t922: f32 = 0.0;
    let mut t923: f32 = 0.0;
    let mut t924: f32 = 0.0;
    let mut t925: f32 = 0.0;
    let mut t926: f32 = 0.0;
    let mut t927: f32 = 0.0;
    let mut t928: f32 = 0.0;
    let mut t929: f32 = 0.0;
    let mut t930: f32 = 0.0;
    let mut t931: f32 = 0.0;
    let mut t932: f32 = 0.0;
    let mut t933: f32 = 0.0;
    let mut t934: f32 = 0.0;
    let mut t935: f32 = 0.0;
    let mut t936: f32 = 0.0;
    let mut t937: f32 = 0.0;
    let mut t938: f32 = 0.0;
    let mut t939: f32 = 0.0;
    let mut t940: bool = false;
    let mut t965: f32 = 0.0;
    let mut t966: f32 = 0.0;
    let mut t967: f32 = 0.0;
    let mut t968: f32 = 0.0;
    let mut t969: f32 = 0.0;
    let mut t970: f32 = 0.0;
    let mut t971: f32 = 0.0;
    let mut t972: f32 = 0.0;
    let mut t973: bool = false;
    let mut t998: f32 = 0.0;
    let mut t999: f32 = 0.0;
    let mut t1000: f32 = 0.0;
    let mut t1001: f32 = 0.0;
    let mut t1002: f32 = 0.0;
    let mut t1003: f32 = 0.0;
    let mut t1004: f32 = 0.0;
    let mut t1005: f32 = 0.0;
    let mut t1006: bool = false;
    let mut t1031: f32 = 0.0;
    let mut t1032: f32 = 0.0;
    let mut t1033: f32 = 0.0;
    let mut t1034: f32 = 0.0;
    let mut t1035: f32 = 0.0;
    let mut t1036: f32 = 0.0;
    let mut t1037: f32 = 0.0;
    let mut t1038: f32 = 0.0;
    let mut t1039: bool = false;
    let mut t1064: f32 = 0.0;
    let mut t1065: f32 = 0.0;
    let mut t1066: f32 = 0.0;
    let mut t1067: f32 = 0.0;
    let mut t1068: f32 = 0.0;
    let mut t1069: f32 = 0.0;
    let mut t1070: f32 = 0.0;
    let mut t1071: f32 = 0.0;
    let mut t1072: bool = false;
    let mut t1097: f32 = 0.0;
    let mut t1098: f32 = 0.0;
    let mut t1099: f32 = 0.0;
    let mut t1100: f32 = 0.0;
    let mut t1101: f32 = 0.0;
    let mut t1102: f32 = 0.0;
    let mut t1103: f32 = 0.0;
    let mut t1104: f32 = 0.0;
    let mut t1105: bool = false;
    let mut t878: f32 = 0.0;
    let mut t879: f32 = 0.0;
    let mut t880: f32 = 0.0;
    let mut t881: f32 = 0.0;
    let mut t882: f32 = 0.0;
    let mut t883: f32 = 0.0;
    t820 = terrain.height(origin[0], origin[2]);
    t821 = (axis[0] * 1.0_f32);
    t822 = (axis[1] * 0.0_f32);
    t823 = (0.0_f32 * axis[0]);
    t824 = (0.0_f32 * axis[1]);
    t825 = (t822 - t821);
    t826 = (axis[2] * 1.0_f32);
    t827 = (axis[2] * 0.0_f32);
    t828 = (t826 - t824);
    t829 = (t823 - t827);
    t830 = (t828 * t828);
    t831 = (t829 * t829);
    t832 = (t831 + t830);
    t833 = (t825 * t825);
    t834 = (t832 + t833);
    t835 = sqrt(t834);
    t836 = (t835 + 0.0010000000474974513_f32);
    t837 = (t828 / t836);
    t838 = (t829 / t836);
    t839 = (t825 / t836);
    t840 = (t838 * axis[0]);
    t841 = (t837 * axis[1]);
    t842 = (t837 * axis[2]);
    t843 = (t838 * axis[2]);
    t844 = (t840 - t841);
    t845 = (t839 * axis[1]);
    t846 = (t839 * axis[0]);
    t847 = (t845 - t843);
    t848 = (t842 - t846);
    t849 = (axis[0] * 0.30000001192092896_f32);
    t850 = (axis[1] * 0.30000001192092896_f32);
    t851 = (axis[2] * 0.30000001192092896_f32);
    t852 = (t847 * 4.0_f32);
    t853 = (t848 * 4.0_f32);
    t854 = (t844 * 4.0_f32);
    t855 = (t837 * 0.30000001192092896_f32);
    t856 = (t838 * 0.30000001192092896_f32);
    t857 = (t839 * 0.30000001192092896_f32);
    t858 = (t847 * 3.0_f32);
    t859 = (t848 * 3.0_f32);
    t860 = (t844 * 3.0_f32);
    t861 = (t858 + origin[0]);
    t862 = (t859 + t820);
    t863 = (t860 + origin[2]);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 164,
        points: vec![
            [t861, t862, t863],
            [t855, t856, t857],
            [t852, t853, t854],
            [t849, t850, t851],
        ],
    });
    for _ in 0..400 {
        t864 = rng.table[usize::from(rng.cursor.wrapping_add(1))];
        t865 = (t864 * 6.283199787139893_f32);
        rng.cursor = rng.cursor.wrapping_add(3);
        t866 = rng.table[usize::from(rng.cursor.wrapping_add(255))];
        t867 = (t866 * 8.0_f32);
        t868 = (t867 + 5.0_f32);
        t869 = rng.table[usize::from(rng.cursor.wrapping_add(0))];
        t870 = (t869 * 4.0_f32);
        t871 = (t868 - 9.0_f32);
        t872 = (t870 - 2.0_f32);
        t873 = (t871 * t871);
        t874 = (t872 * 4.0_f32);
        t875 = (t874 * t872);
        t876 = (t875 + t873);
        t877 = !(t876 > 16.0_f32);
        if t877 {
        } else {
            t878 = (16.0_f32 / t876);
            t879 = sqrt(t878);
            t880 = (t871 * t879);
            t881 = (t880 + 9.0_f32);
            t882 = (t872 * t879);
            t883 = (t882 + 2.0_f32);
        }
        t884 = if t877 { t870 } else { t883 };
        t885 = if t877 { t868 } else { t881 };
        t888 = cos(t865);
        t889 = (t888 * t884);
        t890 = sin(t865);
        t891 = (t890 * t884);
        t892 = (t889 + 0.5_f32);
        rng.cursor = rng.cursor.wrapping_add(1);
        t893 = rng.table[usize::from(rng.cursor.wrapping_add(0))];
        t894 = (t893 * 3.0_f32);
        t895 = (t847 * t885);
        t896 = (t848 * t885);
        t897 = (t844 * t885);
        t898 = (t895 + origin[0]);
        t899 = (t896 + t820);
        t900 = (t897 + origin[2]);
        t901 = (t892 + t898);
        t902 = (t894 + t899);
        t903 = (t891 + t900);
        t904 = (t891 + 0.5_f32);
        t905 = (t889 - 0.5_f32);
        rng.cursor = rng.cursor.wrapping_add(1);
        t906 = rng.table[usize::from(rng.cursor.wrapping_add(0))];
        t907 = (t906 * 3.0_f32);
        t908 = (t847 * t885);
        t909 = (t848 * t885);
        t910 = (t844 * t885);
        t911 = (t908 + origin[0]);
        t912 = (t909 + t820);
        t913 = (t910 + origin[2]);
        t914 = (t905 + t911);
        t915 = (t907 + t912);
        t916 = (t904 + t913);
        rng.cursor = rng.cursor.wrapping_add(1);
        t917 = (t891 - 0.5_f32);
        t918 = rng.table[usize::from(rng.cursor.wrapping_add(0))];
        t919 = (t918 * 3.0_f32);
        t920 = (t847 * t885);
        t921 = (t848 * t885);
        t922 = (t844 * t885);
        t923 = (t920 + origin[0]);
        t924 = (t921 + t820);
        t925 = (t922 + origin[2]);
        t926 = (t905 + t923);
        t927 = (t919 + t924);
        t928 = (t917 + t925);
        t929 = terrain.height(t901, t903);
        t930 = terrain.height(t914, t916);
        t931 = terrain.height(t926, t928);
        t932 = (t901 - 0.0_f32);
        t933 = (t902 - 0.0_f32);
        t934 = (t903 - 0.0_f32);
        t935 = (t933 * 0.0_f32);
        t936 = (t932 * 0.0_f32);
        t937 = (t936 + t935);
        t938 = (t934 * 0.0_f32);
        t939 = (t937 + t938);
        t940 = !(t939 > 9.999999747378752e-05_f32);
        if t940 {
        } else {
        }
        t965 = (t914 - 0.0_f32);
        t966 = (t915 - 0.0_f32);
        t967 = (t916 - 0.0_f32);
        t968 = (t966 * 0.0_f32);
        t969 = (t965 * 0.0_f32);
        t970 = (t969 + t968);
        t971 = (t967 * 0.0_f32);
        t972 = (t970 + t971);
        t973 = !(t972 > 9.999999747378752e-05_f32);
        if t973 {
        } else {
        }
        t998 = (t926 - 0.0_f32);
        t999 = (t927 - 0.0_f32);
        t1000 = (t928 - 0.0_f32);
        t1001 = (t999 * 0.0_f32);
        t1002 = (t998 * 0.0_f32);
        t1003 = (t1002 + t1001);
        t1004 = (t1000 * 0.0_f32);
        t1005 = (t1003 + t1004);
        t1006 = !(t1005 > 9.999999747378752e-05_f32);
        if t1006 {
        } else {
        }
        t1031 = (t901 - 0.0_f32);
        t1032 = (t929 - 0.0_f32);
        t1033 = (t903 - 0.0_f32);
        t1034 = (t1032 * 0.0_f32);
        t1035 = (t1031 * 0.0_f32);
        t1036 = (t1035 + t1034);
        t1037 = (t1033 * 0.0_f32);
        t1038 = (t1036 + t1037);
        t1039 = !(t1038 > 9.999999747378752e-05_f32);
        if t1039 {
        } else {
        }
        t1064 = (t914 - 0.0_f32);
        t1065 = (t930 - 0.0_f32);
        t1066 = (t916 - 0.0_f32);
        t1067 = (t1065 * 0.0_f32);
        t1068 = (t1064 * 0.0_f32);
        t1069 = (t1068 + t1067);
        t1070 = (t1066 * 0.0_f32);
        t1071 = (t1069 + t1070);
        t1072 = !(t1071 > 9.999999747378752e-05_f32);
        if t1072 {
        } else {
        }
        t1097 = (t926 - 0.0_f32);
        t1098 = (t931 - 0.0_f32);
        t1099 = (t928 - 0.0_f32);
        t1100 = (t1098 * 0.0_f32);
        t1101 = (t1097 * 0.0_f32);
        t1102 = (t1101 + t1100);
        t1103 = (t1099 * 0.0_f32);
        t1104 = (t1102 + t1103);
        t1105 = !(t1104 > 9.999999747378752e-05_f32);
        if t1105 {
        } else {
        }
        out.push(Primitive {
            kind,
            shape: "triangle".into(),
            color: 160,
            points: vec![[t965, t966, t967], [t932, t933, t934], [t998, t999, t1000]],
        });
        out.push(Primitive {
            kind,
            shape: "triangle".into(),
            color: 160,
            points: vec![[t932, t933, t934], [t965, t966, t967], [t998, t999, t1000]],
        });
    }
}

pub fn kind_6(
    kind: u8,
    terrain: &Terrain,
    origin: V3,
    axis: V3,
    water: f32,
    rng: &mut RandomState,
    out: &mut Vec<Primitive>,
) {
    let mut t1130: f32 = 0.0;
    let mut t1131: f32 = 0.0;
    let mut t1132: f32 = 0.0;
    let mut t1133: f32 = 0.0;
    let mut t1134: f32 = 0.0;
    let mut t1135: f32 = 0.0;
    let mut t1136: f32 = 0.0;
    let mut t1137: f32 = 0.0;
    let mut t1138: f32 = 0.0;
    let mut t1139: f32 = 0.0;
    let mut t1140: f32 = 0.0;
    let mut t1141: f32 = 0.0;
    let mut t1142: f32 = 0.0;
    let mut t1143: f32 = 0.0;
    let mut t1144: f32 = 0.0;
    let mut t1145: f32 = 0.0;
    let mut t1146: f32 = 0.0;
    let mut t1147: f32 = 0.0;
    let mut t1148: f32 = 0.0;
    let mut t1149: f32 = 0.0;
    let mut t1150: f32 = 0.0;
    let mut t1151: f32 = 0.0;
    let mut t1152: f32 = 0.0;
    let mut t1153: f32 = 0.0;
    let mut t1154: f32 = 0.0;
    let mut t1155: f32 = 0.0;
    let mut t1156: f32 = 0.0;
    let mut t1157: f32 = 0.0;
    let mut t1158: f32 = 0.0;
    let mut t1159: f32 = 0.0;
    let mut t1160: f32 = 0.0;
    let mut t1161: f32 = 0.0;
    let mut t1162: f32 = 0.0;
    let mut t1163: f32 = 0.0;
    let mut t1164: f32 = 0.0;
    let mut t1165: f32 = 0.0;
    let mut t1166: f32 = 0.0;
    let mut t1167: f32 = 0.0;
    let mut t1168: f32 = 0.0;
    let mut t1169: f32 = 0.0;
    let mut t1170: f32 = 0.0;
    let mut t1171: f32 = 0.0;
    let mut t1172: bool = false;
    let mut t1179: f32 = 0.0;
    let mut t1180: f32 = 0.0;
    let mut t1183: f32 = 0.0;
    let mut t1184: f32 = 0.0;
    let mut t1185: f32 = 0.0;
    let mut t1186: f32 = 0.0;
    let mut t1187: f32 = 0.0;
    let mut t1188: f32 = 0.0;
    let mut t1189: f32 = 0.0;
    let mut t1190: f32 = 0.0;
    let mut t1191: f32 = 0.0;
    let mut t1192: f32 = 0.0;
    let mut t1193: f32 = 0.0;
    let mut t1194: f32 = 0.0;
    let mut t1195: f32 = 0.0;
    let mut t1196: f32 = 0.0;
    let mut t1197: f32 = 0.0;
    let mut t1198: f32 = 0.0;
    let mut t1199: f32 = 0.0;
    let mut t1200: f32 = 0.0;
    let mut t1201: f32 = 0.0;
    let mut t1202: f32 = 0.0;
    let mut t1203: f32 = 0.0;
    let mut t1204: f32 = 0.0;
    let mut t1205: f32 = 0.0;
    let mut t1206: f32 = 0.0;
    let mut t1207: f32 = 0.0;
    let mut t1208: f32 = 0.0;
    let mut t1209: f32 = 0.0;
    let mut t1210: f32 = 0.0;
    let mut t1211: f32 = 0.0;
    let mut t1212: f32 = 0.0;
    let mut t1213: f32 = 0.0;
    let mut t1214: f32 = 0.0;
    let mut t1215: f32 = 0.0;
    let mut t1216: f32 = 0.0;
    let mut t1217: f32 = 0.0;
    let mut t1218: f32 = 0.0;
    let mut t1219: f32 = 0.0;
    let mut t1220: f32 = 0.0;
    let mut t1221: f32 = 0.0;
    let mut t1222: f32 = 0.0;
    let mut t1223: f32 = 0.0;
    let mut t1224: f32 = 0.0;
    let mut t1225: f32 = 0.0;
    let mut t1226: f32 = 0.0;
    let mut t1227: f32 = 0.0;
    let mut t1228: f32 = 0.0;
    let mut t1229: f32 = 0.0;
    let mut t1230: f32 = 0.0;
    let mut t1231: f32 = 0.0;
    let mut t1232: f32 = 0.0;
    let mut t1233: f32 = 0.0;
    let mut t1234: f32 = 0.0;
    let mut t1235: bool = false;
    let mut t1260: f32 = 0.0;
    let mut t1261: f32 = 0.0;
    let mut t1262: f32 = 0.0;
    let mut t1263: f32 = 0.0;
    let mut t1264: f32 = 0.0;
    let mut t1265: f32 = 0.0;
    let mut t1266: f32 = 0.0;
    let mut t1267: f32 = 0.0;
    let mut t1268: bool = false;
    let mut t1293: f32 = 0.0;
    let mut t1294: f32 = 0.0;
    let mut t1295: f32 = 0.0;
    let mut t1296: f32 = 0.0;
    let mut t1297: f32 = 0.0;
    let mut t1298: f32 = 0.0;
    let mut t1299: f32 = 0.0;
    let mut t1300: f32 = 0.0;
    let mut t1301: bool = false;
    let mut t1326: f32 = 0.0;
    let mut t1327: f32 = 0.0;
    let mut t1328: f32 = 0.0;
    let mut t1329: f32 = 0.0;
    let mut t1330: f32 = 0.0;
    let mut t1331: f32 = 0.0;
    let mut t1332: f32 = 0.0;
    let mut t1333: f32 = 0.0;
    let mut t1334: bool = false;
    let mut t1359: f32 = 0.0;
    let mut t1360: f32 = 0.0;
    let mut t1361: f32 = 0.0;
    let mut t1362: f32 = 0.0;
    let mut t1363: f32 = 0.0;
    let mut t1364: f32 = 0.0;
    let mut t1365: f32 = 0.0;
    let mut t1366: f32 = 0.0;
    let mut t1367: bool = false;
    let mut t1392: f32 = 0.0;
    let mut t1393: f32 = 0.0;
    let mut t1394: f32 = 0.0;
    let mut t1395: f32 = 0.0;
    let mut t1396: f32 = 0.0;
    let mut t1397: f32 = 0.0;
    let mut t1398: f32 = 0.0;
    let mut t1399: f32 = 0.0;
    let mut t1400: bool = false;
    let mut t1173: f32 = 0.0;
    let mut t1174: f32 = 0.0;
    let mut t1175: f32 = 0.0;
    let mut t1176: f32 = 0.0;
    let mut t1177: f32 = 0.0;
    let mut t1178: f32 = 0.0;
    t1130 = terrain.height(origin[0], origin[2]);
    t1131 = (axis[0] * 1.0_f32);
    t1132 = (axis[1] * 0.0_f32);
    t1133 = (0.0_f32 * axis[0]);
    t1134 = (0.0_f32 * axis[1]);
    t1135 = (t1132 - t1131);
    t1136 = (axis[2] * 1.0_f32);
    t1137 = (axis[2] * 0.0_f32);
    t1138 = (t1136 - t1134);
    t1139 = (t1133 - t1137);
    t1140 = (t1138 * t1138);
    t1141 = (t1139 * t1139);
    t1142 = (t1141 + t1140);
    t1143 = (t1135 * t1135);
    t1144 = (t1142 + t1143);
    t1145 = sqrt(t1144);
    t1146 = (t1145 + 0.0010000000474974513_f32);
    t1147 = (t1138 / t1146);
    t1148 = (t1139 / t1146);
    t1149 = (t1135 / t1146);
    t1150 = (t1148 * axis[0]);
    t1151 = (t1147 * axis[1]);
    t1152 = (t1147 * axis[2]);
    t1153 = (t1148 * axis[2]);
    t1154 = (t1150 - t1151);
    t1155 = (t1149 * axis[1]);
    t1156 = (t1149 * axis[0]);
    t1157 = (t1155 - t1153);
    t1158 = (t1152 - t1156);
    for _ in 0..200 {
        t1159 = rng.table[usize::from(rng.cursor.wrapping_add(1))];
        t1160 = (t1159 * 6.283199787139893_f32);
        rng.cursor = rng.cursor.wrapping_add(3);
        t1161 = rng.table[usize::from(rng.cursor.wrapping_add(255))];
        t1162 = (t1161 * 3.0_f32);
        t1163 = (t1162 - 1.0_f32);
        t1164 = rng.table[usize::from(rng.cursor.wrapping_add(0))];
        t1165 = (t1164 * 3.0_f32);
        t1166 = (t1165 - 1.5_f32);
        t1167 = (t1163 - 1.5_f32);
        t1168 = (t1166 * 4.0_f32);
        t1169 = (t1167 * t1167);
        t1170 = (t1168 * t1166);
        t1171 = (t1170 + t1169);
        t1172 = !(t1171 > 2.25_f32);
        if t1172 {
        } else {
            t1173 = (2.25_f32 / t1171);
            t1174 = sqrt(t1173);
            t1175 = (t1167 * t1174);
            t1176 = (t1175 + 1.5_f32);
            t1177 = (t1166 * t1174);
            t1178 = (t1177 + 1.5_f32);
        }
        t1179 = if t1172 { t1165 } else { t1178 };
        t1180 = if t1172 { t1163 } else { t1176 };
        t1183 = cos(t1160);
        t1184 = (t1183 * t1179);
        t1185 = sin(t1160);
        t1186 = (t1185 * t1179);
        t1187 = (t1184 + 0.5_f32);
        rng.cursor = rng.cursor.wrapping_add(1);
        t1188 = rng.table[usize::from(rng.cursor.wrapping_add(0))];
        t1189 = (t1188 * 2.0_f32);
        t1190 = (t1157 * t1180);
        t1191 = (t1158 * t1180);
        t1192 = (t1154 * t1180);
        t1193 = (t1190 + origin[0]);
        t1194 = (t1191 + t1130);
        t1195 = (t1192 + origin[2]);
        t1196 = (t1187 + t1193);
        t1197 = (t1189 + t1194);
        t1198 = (t1186 + t1195);
        t1199 = (t1186 + 0.5_f32);
        t1200 = (t1184 - 0.5_f32);
        rng.cursor = rng.cursor.wrapping_add(1);
        t1201 = rng.table[usize::from(rng.cursor.wrapping_add(0))];
        t1202 = (t1201 * 2.0_f32);
        t1203 = (t1157 * t1180);
        t1204 = (t1158 * t1180);
        t1205 = (t1154 * t1180);
        t1206 = (t1203 + origin[0]);
        t1207 = (t1204 + t1130);
        t1208 = (t1205 + origin[2]);
        t1209 = (t1200 + t1206);
        t1210 = (t1202 + t1207);
        t1211 = (t1199 + t1208);
        rng.cursor = rng.cursor.wrapping_add(1);
        t1212 = (t1186 - 0.5_f32);
        t1213 = rng.table[usize::from(rng.cursor.wrapping_add(0))];
        t1214 = (t1213 * 2.0_f32);
        t1215 = (t1157 * t1180);
        t1216 = (t1158 * t1180);
        t1217 = (t1154 * t1180);
        t1218 = (t1215 + origin[0]);
        t1219 = (t1216 + t1130);
        t1220 = (t1217 + origin[2]);
        t1221 = (t1200 + t1218);
        t1222 = (t1214 + t1219);
        t1223 = (t1212 + t1220);
        t1224 = terrain.height(t1196, t1198);
        t1225 = terrain.height(t1209, t1211);
        t1226 = terrain.height(t1221, t1223);
        t1227 = (t1196 - 0.0_f32);
        t1228 = (t1197 - 0.0_f32);
        t1229 = (t1198 - 0.0_f32);
        t1230 = (t1228 * 0.0_f32);
        t1231 = (t1227 * 0.0_f32);
        t1232 = (t1231 + t1230);
        t1233 = (t1229 * 0.0_f32);
        t1234 = (t1232 + t1233);
        t1235 = !(t1234 > 9.999999747378752e-05_f32);
        if t1235 {
        } else {
        }
        t1260 = (t1209 - 0.0_f32);
        t1261 = (t1210 - 0.0_f32);
        t1262 = (t1211 - 0.0_f32);
        t1263 = (t1261 * 0.0_f32);
        t1264 = (t1260 * 0.0_f32);
        t1265 = (t1264 + t1263);
        t1266 = (t1262 * 0.0_f32);
        t1267 = (t1265 + t1266);
        t1268 = !(t1267 > 9.999999747378752e-05_f32);
        if t1268 {
        } else {
        }
        t1293 = (t1221 - 0.0_f32);
        t1294 = (t1222 - 0.0_f32);
        t1295 = (t1223 - 0.0_f32);
        t1296 = (t1294 * 0.0_f32);
        t1297 = (t1293 * 0.0_f32);
        t1298 = (t1297 + t1296);
        t1299 = (t1295 * 0.0_f32);
        t1300 = (t1298 + t1299);
        t1301 = !(t1300 > 9.999999747378752e-05_f32);
        if t1301 {
        } else {
        }
        t1326 = (t1196 - 0.0_f32);
        t1327 = (t1224 - 0.0_f32);
        t1328 = (t1198 - 0.0_f32);
        t1329 = (t1327 * 0.0_f32);
        t1330 = (t1326 * 0.0_f32);
        t1331 = (t1330 + t1329);
        t1332 = (t1328 * 0.0_f32);
        t1333 = (t1331 + t1332);
        t1334 = !(t1333 > 9.999999747378752e-05_f32);
        if t1334 {
        } else {
        }
        t1359 = (t1209 - 0.0_f32);
        t1360 = (t1225 - 0.0_f32);
        t1361 = (t1211 - 0.0_f32);
        t1362 = (t1360 * 0.0_f32);
        t1363 = (t1359 * 0.0_f32);
        t1364 = (t1363 + t1362);
        t1365 = (t1361 * 0.0_f32);
        t1366 = (t1364 + t1365);
        t1367 = !(t1366 > 9.999999747378752e-05_f32);
        if t1367 {
        } else {
        }
        t1392 = (t1221 - 0.0_f32);
        t1393 = (t1226 - 0.0_f32);
        t1394 = (t1223 - 0.0_f32);
        t1395 = (t1393 * 0.0_f32);
        t1396 = (t1392 * 0.0_f32);
        t1397 = (t1396 + t1395);
        t1398 = (t1394 * 0.0_f32);
        t1399 = (t1397 + t1398);
        t1400 = !(t1399 > 9.999999747378752e-05_f32);
        if t1400 {
        } else {
        }
        out.push(Primitive {
            kind,
            shape: "triangle".into(),
            color: 156,
            points: vec![
                [t1260, t1261, t1262],
                [t1227, t1228, t1229],
                [t1293, t1294, t1295],
            ],
        });
        out.push(Primitive {
            kind,
            shape: "triangle".into(),
            color: 156,
            points: vec![
                [t1227, t1228, t1229],
                [t1260, t1261, t1262],
                [t1293, t1294, t1295],
            ],
        });
    }
}

pub fn kind_7(
    kind: u8,
    terrain: &Terrain,
    origin: V3,
    axis: V3,
    water: f32,
    rng: &mut RandomState,
    out: &mut Vec<Primitive>,
) {
    let mut t1425: f32 = 0.0;
    let mut t1426: f32 = 0.0;
    let mut t1427: f32 = 0.0;
    let mut t1428: f32 = 0.0;
    let mut t1429: f32 = 0.0;
    let mut t1430: f32 = 0.0;
    let mut t1431: f32 = 0.0;
    let mut t1432: f32 = 0.0;
    let mut t1433: f32 = 0.0;
    let mut t1434: f32 = 0.0;
    let mut t1435: f32 = 0.0;
    let mut t1436: f32 = 0.0;
    let mut t1437: f32 = 0.0;
    let mut t1438: f32 = 0.0;
    let mut t1439: f32 = 0.0;
    let mut t1440: f32 = 0.0;
    let mut t1441: f32 = 0.0;
    let mut t1442: f32 = 0.0;
    let mut t1443: f32 = 0.0;
    let mut t1444: f32 = 0.0;
    let mut t1445: f32 = 0.0;
    let mut t1446: f32 = 0.0;
    let mut t1447: f32 = 0.0;
    let mut t1448: f32 = 0.0;
    let mut t1449: f32 = 0.0;
    let mut t1450: f32 = 0.0;
    let mut t1451: f32 = 0.0;
    let mut t1452: f32 = 0.0;
    let mut t1453: f32 = 0.0;
    let mut t1454: f32 = 0.0;
    let mut t1455: f32 = 0.0;
    let mut t1456: f32 = 0.0;
    let mut t1457: f32 = 0.0;
    let mut t1458: f32 = 0.0;
    let mut t1459: f32 = 0.0;
    let mut t1460: f32 = 0.0;
    let mut t1461: f32 = 0.0;
    let mut t1462: f32 = 0.0;
    let mut t1463: f32 = 0.0;
    let mut t1464: f32 = 0.0;
    let mut t1465: f32 = 0.0;
    let mut t1466: f32 = 0.0;
    let mut t1467: f32 = 0.0;
    let mut t1468: f32 = 0.0;
    let mut t1469: f32 = 0.0;
    let mut t1470: f32 = 0.0;
    let mut t1471: f32 = 0.0;
    let mut t1472: f32 = 0.0;
    let mut t1473: f32 = 0.0;
    let mut t1474: f32 = 0.0;
    let mut t1475: f32 = 0.0;
    let mut t1476: f32 = 0.0;
    let mut t1477: f32 = 0.0;
    let mut t1478: f32 = 0.0;
    let mut t1479: f32 = 0.0;
    let mut t1480: f32 = 0.0;
    let mut t1481: f32 = 0.0;
    let mut t1482: f32 = 0.0;
    let mut t1483: f32 = 0.0;
    let mut t1484: f32 = 0.0;
    let mut t1485: f32 = 0.0;
    let mut t1486: f32 = 0.0;
    let mut t1487: f32 = 0.0;
    let mut t1488: f32 = 0.0;
    let mut t1489: f32 = 0.0;
    let mut t1490: f32 = 0.0;
    let mut t1491: f32 = 0.0;
    let mut t1492: f32 = 0.0;
    let mut t1493: f32 = 0.0;
    let mut t1494: f32 = 0.0;
    let mut t1495: f32 = 0.0;
    let mut t1496: f32 = 0.0;
    let mut t1497: f32 = 0.0;
    let mut t1498: f32 = 0.0;
    let mut t1499: f32 = 0.0;
    let mut t1500: f32 = 0.0;
    let mut t1501: f32 = 0.0;
    let mut t1502: f32 = 0.0;
    let mut t1503: f32 = 0.0;
    let mut t1504: f32 = 0.0;
    let mut t1505: f32 = 0.0;
    let mut t1506: f32 = 0.0;
    let mut t1507: f32 = 0.0;
    let mut t1508: f32 = 0.0;
    let mut t1509: f32 = 0.0;
    let mut t1510: f32 = 0.0;
    let mut t1511: f32 = 0.0;
    let mut t1512: f32 = 0.0;
    let mut t1513: f32 = 0.0;
    let mut t1514: f32 = 0.0;
    let mut t1515: f32 = 0.0;
    let mut t1516: f32 = 0.0;
    let mut t1517: f32 = 0.0;
    let mut t1518: f32 = 0.0;
    let mut t1519: f32 = 0.0;
    let mut t1520: f32 = 0.0;
    let mut t1521: f32 = 0.0;
    let mut t1522: f32 = 0.0;
    let mut t1523: f32 = 0.0;
    let mut t1524: f32 = 0.0;
    let mut t1525: f32 = 0.0;
    let mut t1526: f32 = 0.0;
    let mut t1527: f32 = 0.0;
    let mut t1528: f32 = 0.0;
    let mut t1529: f32 = 0.0;
    let mut t1530: f32 = 0.0;
    let mut t1531: f32 = 0.0;
    let mut t1532: f32 = 0.0;
    let mut t1533: f32 = 0.0;
    let mut t1534: f32 = 0.0;
    let mut t1535: f32 = 0.0;
    let mut t1536: f32 = 0.0;
    let mut t1537: f32 = 0.0;
    let mut t1538: f32 = 0.0;
    let mut t1539: f32 = 0.0;
    let mut t1540: f32 = 0.0;
    let mut t1541: f32 = 0.0;
    let mut t1542: f32 = 0.0;
    let mut t1543: f32 = 0.0;
    let mut t1544: f32 = 0.0;
    let mut t1545: f32 = 0.0;
    let mut t1546: f32 = 0.0;
    let mut t1547: f32 = 0.0;
    let mut t1548: f32 = 0.0;
    let mut t1549: f32 = 0.0;
    let mut t1550: f32 = 0.0;
    let mut t1551: f32 = 0.0;
    let mut t1552: f32 = 0.0;
    let mut t1553: f32 = 0.0;
    let mut t1554: f32 = 0.0;
    let mut t1555: f32 = 0.0;
    let mut t1556: f32 = 0.0;
    let mut t1557: f32 = 0.0;
    let mut t1558: f32 = 0.0;
    let mut t1559: f32 = 0.0;
    let mut t1560: f32 = 0.0;
    let mut t1561: f32 = 0.0;
    let mut t1562: f32 = 0.0;
    let mut t1563: f32 = 0.0;
    let mut t1564: f32 = 0.0;
    let mut t1565: f32 = 0.0;
    let mut t1566: f32 = 0.0;
    let mut t1567: f32 = 0.0;
    let mut t1568: f32 = 0.0;
    let mut t1569: f32 = 0.0;
    let mut t1570: f32 = 0.0;
    let mut t1571: f32 = 0.0;
    let mut t1572: f32 = 0.0;
    let mut t1573: f32 = 0.0;
    let mut t1574: f32 = 0.0;
    let mut t1575: f32 = 0.0;
    let mut t1576: f32 = 0.0;
    let mut t1577: f32 = 0.0;
    let mut t1578: f32 = 0.0;
    let mut t1579: f32 = 0.0;
    let mut t1580: f32 = 0.0;
    let mut t1581: f32 = 0.0;
    let mut t1582: f32 = 0.0;
    let mut t1583: f32 = 0.0;
    let mut t1584: f32 = 0.0;
    let mut t1585: f32 = 0.0;
    let mut t1586: f32 = 0.0;
    let mut t1587: f32 = 0.0;
    let mut t1588: bool = false;
    let mut t1609: f32 = 0.0;
    let mut t1610: f32 = 0.0;
    let mut t1611: f32 = 0.0;
    let mut t1612: f32 = 0.0;
    let mut t1613: f32 = 0.0;
    let mut t1614: bool = false;
    let mut t1635: f32 = 0.0;
    let mut t1636: f32 = 0.0;
    let mut t1637: f32 = 0.0;
    let mut t1638: f32 = 0.0;
    let mut t1639: f32 = 0.0;
    let mut t1640: bool = false;
    let mut t1661: f32 = 0.0;
    let mut t1662: f32 = 0.0;
    let mut t1663: f32 = 0.0;
    let mut t1664: f32 = 0.0;
    let mut t1665: f32 = 0.0;
    let mut t1666: bool = false;
    let mut t1687: f32 = 0.0;
    let mut t1688: f32 = 0.0;
    let mut t1689: f32 = 0.0;
    let mut t1690: f32 = 0.0;
    let mut t1691: f32 = 0.0;
    let mut t1692: bool = false;
    let mut t1713: f32 = 0.0;
    let mut t1714: f32 = 0.0;
    let mut t1715: f32 = 0.0;
    let mut t1716: f32 = 0.0;
    let mut t1717: f32 = 0.0;
    let mut t1718: bool = false;
    t1425 = terrain.height(origin[0], origin[2]);
    t1426 = (axis[0] * 1.0_f32);
    t1427 = (axis[1] * 0.0_f32);
    t1428 = (0.0_f32 * axis[0]);
    t1429 = (0.0_f32 * axis[1]);
    t1430 = (t1427 - t1426);
    t1431 = (axis[2] * 1.0_f32);
    t1432 = (axis[2] * 0.0_f32);
    t1433 = (t1431 - t1429);
    t1434 = (t1428 - t1432);
    t1435 = (t1433 * t1433);
    t1436 = (t1434 * t1434);
    t1437 = (t1436 + t1435);
    t1438 = (t1430 * t1430);
    t1439 = (t1437 + t1438);
    t1440 = sqrt(t1439);
    t1441 = (t1440 + 0.0010000000474974513_f32);
    t1442 = (t1433 / t1441);
    t1443 = (t1434 / t1441);
    t1444 = (t1430 / t1441);
    t1445 = (t1442 * axis[1]);
    t1446 = (t1442 * axis[2]);
    t1447 = (t1443 * axis[2]);
    t1448 = (t1443 * axis[0]);
    t1449 = (t1448 - t1445);
    t1450 = (t1444 * axis[1]);
    t1451 = (t1444 * axis[0]);
    t1452 = (t1450 - t1447);
    t1453 = (t1446 - t1451);
    t1454 = (axis[0] * 0.10000000149011612_f32);
    t1455 = (axis[1] * 0.10000000149011612_f32);
    t1456 = (axis[2] * 0.10000000149011612_f32);
    t1457 = (t1452 * 3.0_f32);
    t1458 = (t1453 * 3.0_f32);
    t1459 = (t1449 * 3.0_f32);
    t1460 = (t1442 * 0.10000000149011612_f32);
    t1461 = (t1443 * 0.10000000149011612_f32);
    t1462 = (t1444 * 0.10000000149011612_f32);
    t1463 = (t1452 * 2.0_f32);
    t1464 = (t1453 * 2.0_f32);
    t1465 = (t1449 * 2.0_f32);
    t1466 = (t1463 + origin[0]);
    t1467 = (t1464 + t1425);
    t1468 = (t1465 + origin[2]);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 168,
        points: vec![
            [t1466, t1467, t1468],
            [t1460, t1461, t1462],
            [t1457, t1458, t1459],
            [t1454, t1455, t1456],
        ],
    });
    t1469 = (axis[0] * 0.15000000596046448_f32);
    t1470 = (axis[1] * 0.15000000596046448_f32);
    t1471 = (axis[2] * 0.15000000596046448_f32);
    t1472 = (t1442 * 1.0_f32);
    t1473 = (t1443 * 1.0_f32);
    t1474 = (t1444 * 1.0_f32);
    t1475 = (t1452 * 5.0_f32);
    t1476 = (t1453 * 5.0_f32);
    t1477 = (t1449 * 5.0_f32);
    t1478 = (t1475 + origin[0]);
    t1479 = (t1476 + t1425);
    t1480 = (t1477 + origin[2]);
    t1481 = (t1472 + t1478);
    t1482 = (t1473 + t1479);
    t1483 = (t1474 + t1480);
    t1484 = (t1469 + t1481);
    t1485 = (t1470 + t1482);
    t1486 = (t1471 + t1483);
    t1487 = (t1484 - 0.0_f32);
    t1488 = (t1485 - 0.0_f32);
    t1489 = (t1486 - 0.0_f32);
    t1490 = (axis[0] * 0.15000000596046448_f32);
    t1491 = (axis[1] * 0.15000000596046448_f32);
    t1492 = (axis[2] * 0.15000000596046448_f32);
    t1493 = (t1442 * 1.0_f32);
    t1494 = (t1443 * 1.0_f32);
    t1495 = (t1444 * 1.0_f32);
    t1496 = (t1452 * 5.0_f32);
    t1497 = (t1453 * 5.0_f32);
    t1498 = (t1449 * 5.0_f32);
    t1499 = (t1496 + origin[0]);
    t1500 = (t1497 + t1425);
    t1501 = (t1498 + origin[2]);
    t1502 = (t1499 - t1493);
    t1503 = (t1500 - t1494);
    t1504 = (t1501 - t1495);
    t1505 = (t1490 + t1502);
    t1506 = (t1491 + t1503);
    t1507 = (t1492 + t1504);
    t1508 = (t1505 - 0.0_f32);
    t1509 = (t1506 - 0.0_f32);
    t1510 = (t1507 - 0.0_f32);
    t1511 = (axis[0] * 0.15000000596046448_f32);
    t1512 = (axis[1] * 0.15000000596046448_f32);
    t1513 = (axis[2] * 0.15000000596046448_f32);
    t1514 = (t1452 * 3.0_f32);
    t1515 = (t1453 * 3.0_f32);
    t1516 = (t1449 * 3.0_f32);
    t1517 = (t1514 + origin[0]);
    t1518 = (t1515 + t1425);
    t1519 = (t1516 + origin[2]);
    t1520 = (t1511 + t1517);
    t1521 = (t1512 + t1518);
    t1522 = (t1513 + t1519);
    t1523 = (t1520 - 0.0_f32);
    t1524 = (t1521 - 0.0_f32);
    t1525 = (t1522 - 0.0_f32);
    t1526 = (axis[0] * 0.15000000596046448_f32);
    t1527 = (axis[1] * 0.15000000596046448_f32);
    t1528 = (axis[2] * 0.15000000596046448_f32);
    t1529 = (t1442 * 0.6000000238418579_f32);
    t1530 = (t1443 * 0.6000000238418579_f32);
    t1531 = (t1444 * 0.6000000238418579_f32);
    t1532 = (t1452 * 4.599999904632568_f32);
    t1533 = (t1453 * 4.599999904632568_f32);
    t1534 = (t1449 * 4.599999904632568_f32);
    t1535 = (t1532 + origin[0]);
    t1536 = (t1533 + t1425);
    t1537 = (t1534 + origin[2]);
    t1538 = (t1529 + t1535);
    t1539 = (t1530 + t1536);
    t1540 = (t1531 + t1537);
    t1541 = (t1526 + t1538);
    t1542 = (t1527 + t1539);
    t1543 = (t1528 + t1540);
    t1544 = (t1541 - 0.0_f32);
    t1545 = (t1542 - 0.0_f32);
    t1546 = (t1543 - 0.0_f32);
    t1547 = (axis[0] * 0.15000000596046448_f32);
    t1548 = (axis[1] * 0.15000000596046448_f32);
    t1549 = (axis[2] * 0.15000000596046448_f32);
    t1550 = (t1442 * 0.6000000238418579_f32);
    t1551 = (t1443 * 0.6000000238418579_f32);
    t1552 = (t1444 * 0.6000000238418579_f32);
    t1553 = (t1452 * 4.599999904632568_f32);
    t1554 = (t1453 * 4.599999904632568_f32);
    t1555 = (t1449 * 4.599999904632568_f32);
    t1556 = (t1553 + origin[0]);
    t1557 = (t1554 + t1425);
    t1558 = (t1555 + origin[2]);
    t1559 = (t1556 - t1550);
    t1560 = (t1557 - t1551);
    t1561 = (t1558 - t1552);
    t1562 = (t1547 + t1559);
    t1563 = (t1548 + t1560);
    t1564 = (t1549 + t1561);
    t1565 = (t1562 - 0.0_f32);
    t1566 = (t1563 - 0.0_f32);
    t1567 = (t1564 - 0.0_f32);
    t1568 = (axis[0] * 0.15000000596046448_f32);
    t1569 = (axis[1] * 0.15000000596046448_f32);
    t1570 = (axis[2] * 0.15000000596046448_f32);
    t1571 = (t1452 * 3.4000000953674316_f32);
    t1572 = (t1453 * 3.4000000953674316_f32);
    t1573 = (t1449 * 3.4000000953674316_f32);
    t1574 = (t1571 + origin[0]);
    t1575 = (t1572 + t1425);
    t1576 = (t1573 + origin[2]);
    t1577 = (t1568 + t1574);
    t1578 = (t1569 + t1575);
    t1579 = (t1570 + t1576);
    t1580 = (t1577 - 0.0_f32);
    t1581 = (t1578 - 0.0_f32);
    t1582 = (t1579 - 0.0_f32);
    t1583 = (t1487 * 0.0_f32);
    t1584 = (t1488 * 0.0_f32);
    t1585 = (t1583 + t1584);
    t1586 = (t1489 * 0.0_f32);
    t1587 = (t1585 + t1586);
    t1588 = !(t1587 > 9.999999747378752e-05_f32);
    if t1588 {
    } else {
    }
    t1609 = (t1509 * 0.0_f32);
    t1610 = (t1508 * 0.0_f32);
    t1611 = (t1609 + t1610);
    t1612 = (t1510 * 0.0_f32);
    t1613 = (t1611 + t1612);
    t1614 = !(t1613 > 9.999999747378752e-05_f32);
    if t1614 {
    } else {
    }
    t1635 = (t1524 * 0.0_f32);
    t1636 = (t1523 * 0.0_f32);
    t1637 = (t1635 + t1636);
    t1638 = (t1525 * 0.0_f32);
    t1639 = (t1637 + t1638);
    t1640 = !(t1639 > 9.999999747378752e-05_f32);
    if t1640 {
    } else {
    }
    t1661 = (t1545 * 0.0_f32);
    t1662 = (t1544 * 0.0_f32);
    t1663 = (t1661 + t1662);
    t1664 = (t1546 * 0.0_f32);
    t1665 = (t1663 + t1664);
    t1666 = !(t1665 > 9.999999747378752e-05_f32);
    if t1666 {
    } else {
    }
    t1687 = (t1566 * 0.0_f32);
    t1688 = (t1565 * 0.0_f32);
    t1689 = (t1688 + t1687);
    t1690 = (t1567 * 0.0_f32);
    t1691 = (t1689 + t1690);
    t1692 = !(t1691 > 9.999999747378752e-05_f32);
    if t1692 {
    } else {
    }
    t1713 = (t1580 * 0.0_f32);
    t1714 = (t1581 * 0.0_f32);
    t1715 = (t1714 + t1713);
    t1716 = (t1582 * 0.0_f32);
    t1717 = (t1715 + t1716);
    t1718 = !(t1717 > 9.999999747378752e-05_f32);
    if t1718 {
    } else {
    }
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 172,
        points: vec![
            [t1565, t1566, t1567],
            [t1544, t1545, t1546],
            [t1580, t1581, t1582],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 148,
        points: vec![
            [t1508, t1509, t1510],
            [t1487, t1488, t1489],
            [t1523, t1524, t1525],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 168,
        points: vec![
            [t1523, t1524, t1525],
            [t1487, t1488, t1489],
            [t1508, t1509, t1510],
        ],
    });
}

pub fn kind_8(
    kind: u8,
    terrain: &Terrain,
    origin: V3,
    axis: V3,
    water: f32,
    rng: &mut RandomState,
    out: &mut Vec<Primitive>,
) {
    let mut t1741: f32 = 0.0;
    let mut t1742: f32 = 0.0;
    let mut t1743: f32 = 0.0;
    let mut t1744: f32 = 0.0;
    let mut t1745: f32 = 0.0;
    let mut t1746: f32 = 0.0;
    let mut t1747: f32 = 0.0;
    let mut t1748: f32 = 0.0;
    let mut t1749: f32 = 0.0;
    let mut t1750: f32 = 0.0;
    let mut t1751: f32 = 0.0;
    let mut t1752: f32 = 0.0;
    let mut t1753: f32 = 0.0;
    let mut t1754: f32 = 0.0;
    let mut t1755: f32 = 0.0;
    let mut t1756: f32 = 0.0;
    let mut t1757: f32 = 0.0;
    let mut t1758: f32 = 0.0;
    let mut t1759: f32 = 0.0;
    let mut t1760: f32 = 0.0;
    let mut t1761: f32 = 0.0;
    let mut t1762: f32 = 0.0;
    let mut t1763: f32 = 0.0;
    let mut t1764: f32 = 0.0;
    let mut t1765: f32 = 0.0;
    let mut t1766: f32 = 0.0;
    let mut t1767: f32 = 0.0;
    let mut t1768: f32 = 0.0;
    let mut t1769: f32 = 0.0;
    let mut t1770: f32 = 0.0;
    let mut t1772: f32 = 0.0;
    let mut t1773: f32 = 0.0;
    let mut t1775: f32 = 0.0;
    let mut t1776: f32 = 0.0;
    let mut t1778: f32 = 0.0;
    let mut t1779: f32 = 0.0;
    let mut t1781: f32 = 0.0;
    let mut t1782: f32 = 0.0;
    let mut t1784: f32 = 0.0;
    let mut t1785: f32 = 0.0;
    let mut t1787: f32 = 0.0;
    let mut t1788: f32 = 0.0;
    let mut t1790: f32 = 0.0;
    let mut t1791: f32 = 0.0;
    let mut t1793: f32 = 0.0;
    let mut t1794: f32 = 0.0;
    let mut t1796: f32 = 0.0;
    let mut t1797: f32 = 0.0;
    let mut t1799: f32 = 0.0;
    let mut t1800: f32 = 0.0;
    let mut t1802: f32 = 0.0;
    let mut t1803: f32 = 0.0;
    let mut t1805: f32 = 0.0;
    let mut t1806: f32 = 0.0;
    let mut t1808: f32 = 0.0;
    let mut t1809: f32 = 0.0;
    let mut t1811: f32 = 0.0;
    let mut t1812: f32 = 0.0;
    let mut t1814: f32 = 0.0;
    let mut t1815: f32 = 0.0;
    let mut t1817: f32 = 0.0;
    let mut t1818: f32 = 0.0;
    let mut t1819: f32 = 0.0;
    let mut t1820: f32 = 0.0;
    let mut t1821: f32 = 0.0;
    let mut t1822: f32 = 0.0;
    let mut t1823: f32 = 0.0;
    let mut t1824: f32 = 0.0;
    let mut t1825: f32 = 0.0;
    let mut t1826: f32 = 0.0;
    let mut t1827: bool = false;
    let mut t1852: f32 = 0.0;
    let mut t1853: f32 = 0.0;
    let mut t1854: f32 = 0.0;
    let mut t1855: f32 = 0.0;
    let mut t1856: f32 = 0.0;
    let mut t1857: f32 = 0.0;
    let mut t1858: f32 = 0.0;
    let mut t1859: f32 = 0.0;
    let mut t1860: f32 = 0.0;
    let mut t1861: bool = false;
    let mut t1886: f32 = 0.0;
    let mut t1887: f32 = 0.0;
    let mut t1888: f32 = 0.0;
    let mut t1889: f32 = 0.0;
    let mut t1890: f32 = 0.0;
    let mut t1891: f32 = 0.0;
    let mut t1892: f32 = 0.0;
    let mut t1893: f32 = 0.0;
    let mut t1894: f32 = 0.0;
    let mut t1895: bool = false;
    let mut t1920: f32 = 0.0;
    let mut t1921: f32 = 0.0;
    let mut t1922: f32 = 0.0;
    let mut t1923: f32 = 0.0;
    let mut t1924: f32 = 0.0;
    let mut t1925: f32 = 0.0;
    let mut t1926: f32 = 0.0;
    let mut t1927: f32 = 0.0;
    let mut t1928: f32 = 0.0;
    let mut t1929: bool = false;
    let mut t1954: f32 = 0.0;
    let mut t1955: f32 = 0.0;
    let mut t1956: f32 = 0.0;
    let mut t1957: f32 = 0.0;
    let mut t1958: f32 = 0.0;
    let mut t1959: f32 = 0.0;
    let mut t1960: f32 = 0.0;
    let mut t1961: f32 = 0.0;
    let mut t1962: f32 = 0.0;
    let mut t1963: f32 = 0.0;
    let mut t1964: f32 = 0.0;
    let mut t1965: f32 = 0.0;
    let mut t1966: f32 = 0.0;
    let mut t1967: f32 = 0.0;
    let mut t1968: f32 = 0.0;
    let mut t1969: f32 = 0.0;
    let mut t1970: f32 = 0.0;
    let mut t1971: f32 = 0.0;
    let mut t1972: f32 = 0.0;
    let mut t1973: f32 = 0.0;
    let mut t1974: f32 = 0.0;
    let mut t1975: f32 = 0.0;
    let mut t1976: f32 = 0.0;
    let mut t1977: f32 = 0.0;
    let mut t1978: f32 = 0.0;
    let mut t1979: f32 = 0.0;
    let mut t1980: f32 = 0.0;
    let mut t1981: f32 = 0.0;
    let mut t1982: f32 = 0.0;
    let mut t1983: f32 = 0.0;
    t1741 = terrain.height(origin[0], origin[2]);
    t1742 = (axis[0] * 1.0_f32);
    t1743 = (axis[1] * 0.0_f32);
    t1744 = (0.0_f32 * axis[0]);
    t1745 = (0.0_f32 * axis[1]);
    t1746 = (t1743 - t1742);
    t1747 = (axis[2] * 1.0_f32);
    t1748 = (axis[2] * 0.0_f32);
    t1749 = (t1747 - t1745);
    t1750 = (t1744 - t1748);
    t1751 = (t1749 * t1749);
    t1752 = (t1750 * t1750);
    t1753 = (t1752 + t1751);
    t1754 = (t1746 * t1746);
    t1755 = (t1753 + t1754);
    t1756 = sqrt(t1755);
    t1757 = (t1756 + 0.0010000000474974513_f32);
    t1758 = (t1749 / t1757);
    t1759 = (t1750 / t1757);
    t1760 = (t1746 / t1757);
    t1761 = (t1759 * axis[0]);
    t1762 = (t1758 * axis[1]);
    t1763 = (t1758 * axis[2]);
    t1764 = (t1759 * axis[2]);
    t1765 = (t1761 - t1762);
    t1766 = (t1760 * axis[1]);
    t1767 = (t1760 * axis[0]);
    t1768 = (t1766 - t1764);
    t1769 = (t1763 - t1767);
    t1770 = (axis[0] * 0.4000000059604645_f32);
    t1772 = (axis[2] * 0.4000000059604645_f32);
    t1773 = (t1758 * 0.4000000059604645_f32);
    t1775 = (t1760 * 0.4000000059604645_f32);
    t1776 = (t1773 + origin[0]);
    t1778 = (t1775 + origin[2]);
    t1779 = (t1770 + t1776);
    t1781 = (t1772 + t1778);
    t1782 = (axis[0] * 0.4000000059604645_f32);
    t1784 = (axis[2] * 0.4000000059604645_f32);
    t1785 = (t1758 * 0.4000000059604645_f32);
    t1787 = (t1760 * 0.4000000059604645_f32);
    t1788 = (t1785 + origin[0]);
    t1790 = (t1787 + origin[2]);
    t1791 = (t1788 - t1782);
    t1793 = (t1790 - t1784);
    t1794 = (axis[0] * 0.4000000059604645_f32);
    t1796 = (axis[2] * 0.4000000059604645_f32);
    t1797 = (t1758 * 0.4000000059604645_f32);
    t1799 = (t1760 * 0.4000000059604645_f32);
    t1800 = (origin[0] - t1797);
    t1802 = (origin[2] - t1799);
    t1803 = (t1794 + t1800);
    t1805 = (t1796 + t1802);
    t1806 = (axis[0] * 0.4000000059604645_f32);
    t1808 = (axis[2] * 0.4000000059604645_f32);
    t1809 = (t1758 * 0.4000000059604645_f32);
    t1811 = (t1760 * 0.4000000059604645_f32);
    t1812 = (origin[0] - t1809);
    t1814 = (origin[2] - t1811);
    t1815 = (t1812 - t1806);
    t1817 = (t1814 - t1808);
    t1818 = terrain.height(t1779, t1781);
    t1819 = (t1779 - 0.0_f32);
    t1820 = (t1818 - 0.0_f32);
    t1821 = (t1781 - 0.0_f32);
    t1822 = (t1820 * 0.0_f32);
    t1823 = (t1819 * 0.0_f32);
    t1824 = (t1822 + t1823);
    t1825 = (t1821 * 0.0_f32);
    t1826 = (t1824 + t1825);
    t1827 = !(t1826 > 9.999999747378752e-05_f32);
    if t1827 {
    } else {
    }
    t1852 = terrain.height(t1791, t1793);
    t1853 = (t1791 - 0.0_f32);
    t1854 = (t1852 - 0.0_f32);
    t1855 = (t1793 - 0.0_f32);
    t1856 = (t1854 * 0.0_f32);
    t1857 = (t1853 * 0.0_f32);
    t1858 = (t1856 + t1857);
    t1859 = (t1855 * 0.0_f32);
    t1860 = (t1858 + t1859);
    t1861 = !(t1860 > 9.999999747378752e-05_f32);
    if t1861 {
    } else {
    }
    t1886 = terrain.height(t1803, t1805);
    t1887 = (t1803 - 0.0_f32);
    t1888 = (t1886 - 0.0_f32);
    t1889 = (t1805 - 0.0_f32);
    t1890 = (t1888 * 0.0_f32);
    t1891 = (t1887 * 0.0_f32);
    t1892 = (t1890 + t1891);
    t1893 = (t1889 * 0.0_f32);
    t1894 = (t1892 + t1893);
    t1895 = !(t1894 > 9.999999747378752e-05_f32);
    if t1895 {
    } else {
    }
    t1920 = terrain.height(t1815, t1817);
    t1921 = (t1815 - 0.0_f32);
    t1922 = (t1920 - 0.0_f32);
    t1923 = (t1817 - 0.0_f32);
    t1924 = (t1922 * 0.0_f32);
    t1925 = (t1921 * 0.0_f32);
    t1926 = (t1924 + t1925);
    t1927 = (t1923 * 0.0_f32);
    t1928 = (t1926 + t1927);
    t1929 = !(t1928 > 9.999999747378752e-05_f32);
    if t1929 {
    } else {
    }
    t1954 = (axis[0] * 0.15000000596046448_f32);
    t1955 = (axis[1] * 0.15000000596046448_f32);
    t1956 = (axis[2] * 0.15000000596046448_f32);
    t1957 = (t1768 * 3.0_f32);
    t1958 = (t1769 * 3.0_f32);
    t1959 = (t1765 * 3.0_f32);
    t1960 = (t1758 * 0.15000000596046448_f32);
    t1961 = (t1759 * 0.15000000596046448_f32);
    t1962 = (t1760 * 0.15000000596046448_f32);
    t1963 = (t1768 * 2.0_f32);
    t1964 = (t1769 * 2.0_f32);
    t1965 = (t1765 * 2.0_f32);
    t1966 = (t1963 + origin[0]);
    t1967 = (t1964 + t1741);
    t1968 = (t1965 + origin[2]);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 168,
        points: vec![
            [t1966, t1967, t1968],
            [t1960, t1961, t1962],
            [t1957, t1958, t1959],
            [t1954, t1955, t1956],
        ],
    });
    t1969 = (axis[0] * 0.4000000059604645_f32);
    t1970 = (axis[1] * 0.4000000059604645_f32);
    t1971 = (axis[2] * 0.4000000059604645_f32);
    t1972 = (t1768 * 0.30000001192092896_f32);
    t1973 = (t1769 * 0.30000001192092896_f32);
    t1974 = (t1765 * 0.30000001192092896_f32);
    t1975 = (t1758 * 0.4000000059604645_f32);
    t1976 = (t1759 * 0.4000000059604645_f32);
    t1977 = (t1760 * 0.4000000059604645_f32);
    t1978 = (t1768 * 5.300000190734863_f32);
    t1979 = (t1769 * 5.300000190734863_f32);
    t1980 = (t1765 * 5.300000190734863_f32);
    t1981 = (t1978 + origin[0]);
    t1982 = (t1979 + t1741);
    t1983 = (t1980 + origin[2]);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 176,
        points: vec![
            [t1981, t1982, t1983],
            [t1975, t1976, t1977],
            [t1972, t1973, t1974],
            [t1969, t1970, t1971],
        ],
    });
}

pub fn kind_9(
    kind: u8,
    terrain: &Terrain,
    origin: V3,
    axis: V3,
    water: f32,
    rng: &mut RandomState,
    out: &mut Vec<Primitive>,
) {
    let mut t1984: f32 = 0.0;
    let mut t1985: f32 = 0.0;
    let mut t1986: f32 = 0.0;
    let mut t1987: f32 = 0.0;
    let mut t1988: f32 = 0.0;
    let mut t1989: f32 = 0.0;
    let mut t1990: f32 = 0.0;
    let mut t1991: f32 = 0.0;
    let mut t1992: f32 = 0.0;
    let mut t1993: f32 = 0.0;
    let mut t1994: f32 = 0.0;
    let mut t1995: f32 = 0.0;
    let mut t1996: f32 = 0.0;
    let mut t1997: f32 = 0.0;
    let mut t1998: f32 = 0.0;
    let mut t1999: f32 = 0.0;
    let mut t2000: f32 = 0.0;
    let mut t2001: f32 = 0.0;
    let mut t2002: f32 = 0.0;
    let mut t2003: f32 = 0.0;
    let mut t2004: f32 = 0.0;
    let mut t2005: f32 = 0.0;
    let mut t2006: f32 = 0.0;
    let mut t2007: f32 = 0.0;
    let mut t2008: f32 = 0.0;
    let mut t2009: f32 = 0.0;
    let mut t2010: f32 = 0.0;
    let mut t2011: f32 = 0.0;
    let mut t2012: f32 = 0.0;
    let mut t2013: f32 = 0.0;
    let mut t2014: f32 = 0.0;
    let mut t2015: f32 = 0.0;
    let mut t2016: f32 = 0.0;
    let mut t2017: f32 = 0.0;
    let mut t2018: f32 = 0.0;
    let mut t2019: f32 = 0.0;
    let mut t2020: f32 = 0.0;
    let mut t2021: f32 = 0.0;
    let mut t2022: f32 = 0.0;
    let mut t2023: f32 = 0.0;
    let mut t2024: f32 = 0.0;
    let mut t2025: f32 = 0.0;
    let mut t2026: f32 = 0.0;
    let mut t2027: f32 = 0.0;
    let mut t2028: f32 = 0.0;
    let mut t2029: f32 = 0.0;
    let mut t2030: f32 = 0.0;
    let mut t2031: f32 = 0.0;
    let mut t2032: f32 = 0.0;
    let mut t2033: f32 = 0.0;
    let mut t2034: f32 = 0.0;
    let mut t2035: f32 = 0.0;
    let mut t2036: f32 = 0.0;
    let mut t2037: f32 = 0.0;
    let mut t2038: f32 = 0.0;
    let mut t2039: f32 = 0.0;
    let mut t2040: f32 = 0.0;
    let mut t2041: f32 = 0.0;
    let mut t2042: f32 = 0.0;
    let mut t2043: f32 = 0.0;
    let mut t2044: f32 = 0.0;
    let mut t2045: f32 = 0.0;
    let mut t2046: f32 = 0.0;
    let mut t2047: f32 = 0.0;
    let mut t2048: f32 = 0.0;
    let mut t2049: f32 = 0.0;
    let mut t2050: f32 = 0.0;
    let mut t2051: f32 = 0.0;
    let mut t2052: f32 = 0.0;
    let mut t2053: f32 = 0.0;
    let mut t2054: f32 = 0.0;
    let mut t2055: f32 = 0.0;
    let mut t2056: f32 = 0.0;
    let mut t2057: f32 = 0.0;
    let mut t2058: f32 = 0.0;
    let mut t2059: f32 = 0.0;
    let mut t2060: f32 = 0.0;
    let mut t2061: f32 = 0.0;
    let mut t2062: f32 = 0.0;
    let mut t2063: f32 = 0.0;
    let mut t2064: f32 = 0.0;
    let mut t2065: f32 = 0.0;
    let mut t2066: f32 = 0.0;
    let mut t2067: f32 = 0.0;
    let mut t2068: f32 = 0.0;
    let mut t2069: f32 = 0.0;
    let mut t2070: f32 = 0.0;
    let mut t2071: f32 = 0.0;
    let mut t2072: f32 = 0.0;
    let mut t2073: f32 = 0.0;
    let mut t2074: f32 = 0.0;
    let mut t2075: f32 = 0.0;
    let mut t2076: f32 = 0.0;
    let mut t2077: f32 = 0.0;
    let mut t2078: f32 = 0.0;
    let mut t2079: f32 = 0.0;
    let mut t2080: f32 = 0.0;
    let mut t2081: f32 = 0.0;
    let mut t2082: f32 = 0.0;
    let mut t2083: f32 = 0.0;
    let mut t2084: f32 = 0.0;
    let mut t2085: f32 = 0.0;
    let mut t2086: f32 = 0.0;
    let mut t2087: f32 = 0.0;
    let mut t2088: f32 = 0.0;
    let mut t2089: f32 = 0.0;
    let mut t2090: f32 = 0.0;
    let mut t2091: f32 = 0.0;
    let mut t2092: f32 = 0.0;
    let mut t2093: f32 = 0.0;
    let mut t2094: f32 = 0.0;
    let mut t2095: f32 = 0.0;
    let mut t2096: f32 = 0.0;
    let mut t2097: f32 = 0.0;
    let mut t2098: f32 = 0.0;
    let mut t2099: f32 = 0.0;
    let mut t2100: f32 = 0.0;
    let mut t2101: f32 = 0.0;
    let mut t2102: f32 = 0.0;
    let mut t2103: f32 = 0.0;
    let mut t2104: f32 = 0.0;
    let mut t2105: f32 = 0.0;
    let mut t2106: f32 = 0.0;
    let mut t2107: f32 = 0.0;
    let mut t2108: f32 = 0.0;
    let mut t2109: f32 = 0.0;
    let mut t2110: f32 = 0.0;
    let mut t2111: f32 = 0.0;
    let mut t2112: f32 = 0.0;
    let mut t2113: f32 = 0.0;
    let mut t2114: f32 = 0.0;
    let mut t2115: f32 = 0.0;
    let mut t2116: f32 = 0.0;
    let mut t2117: f32 = 0.0;
    let mut t2118: f32 = 0.0;
    let mut t2119: f32 = 0.0;
    let mut t2120: f32 = 0.0;
    let mut t2121: f32 = 0.0;
    let mut t2122: f32 = 0.0;
    let mut t2123: f32 = 0.0;
    let mut t2124: f32 = 0.0;
    let mut t2125: f32 = 0.0;
    let mut t2126: f32 = 0.0;
    let mut t2127: f32 = 0.0;
    let mut t2128: f32 = 0.0;
    let mut t2129: f32 = 0.0;
    let mut t2130: f32 = 0.0;
    let mut t2131: f32 = 0.0;
    let mut t2132: f32 = 0.0;
    let mut t2133: f32 = 0.0;
    let mut t2134: f32 = 0.0;
    let mut t2135: f32 = 0.0;
    let mut t2136: f32 = 0.0;
    let mut t2137: f32 = 0.0;
    let mut t2138: f32 = 0.0;
    let mut t2139: f32 = 0.0;
    let mut t2140: f32 = 0.0;
    let mut t2141: f32 = 0.0;
    let mut t2142: f32 = 0.0;
    let mut t2143: f32 = 0.0;
    let mut t2144: f32 = 0.0;
    let mut t2145: f32 = 0.0;
    let mut t2146: f32 = 0.0;
    let mut t2147: f32 = 0.0;
    let mut t2148: f32 = 0.0;
    let mut t2149: f32 = 0.0;
    let mut t2150: f32 = 0.0;
    let mut t2151: f32 = 0.0;
    let mut t2152: f32 = 0.0;
    let mut t2153: f32 = 0.0;
    let mut t2154: f32 = 0.0;
    let mut t2155: f32 = 0.0;
    let mut t2156: f32 = 0.0;
    let mut t2157: f32 = 0.0;
    let mut t2158: f32 = 0.0;
    let mut t2159: f32 = 0.0;
    let mut t2160: f32 = 0.0;
    let mut t2161: f32 = 0.0;
    let mut t2162: f32 = 0.0;
    let mut t2163: f32 = 0.0;
    let mut t2164: f32 = 0.0;
    let mut t2165: f32 = 0.0;
    let mut t2166: f32 = 0.0;
    let mut t2167: f32 = 0.0;
    let mut t2168: f32 = 0.0;
    let mut t2169: f32 = 0.0;
    let mut t2170: f32 = 0.0;
    let mut t2171: bool = false;
    let mut t2196: f32 = 0.0;
    let mut t2197: f32 = 0.0;
    let mut t2198: f32 = 0.0;
    let mut t2199: f32 = 0.0;
    let mut t2200: f32 = 0.0;
    let mut t2201: bool = false;
    let mut t2226: f32 = 0.0;
    let mut t2227: f32 = 0.0;
    let mut t2228: f32 = 0.0;
    let mut t2229: f32 = 0.0;
    let mut t2230: f32 = 0.0;
    let mut t2231: bool = false;
    let mut t2256: f32 = 0.0;
    let mut t2257: f32 = 0.0;
    let mut t2258: f32 = 0.0;
    let mut t2259: f32 = 0.0;
    let mut t2260: f32 = 0.0;
    let mut t2261: bool = false;
    let mut t2286: f32 = 0.0;
    let mut t2287: f32 = 0.0;
    let mut t2288: f32 = 0.0;
    let mut t2289: f32 = 0.0;
    let mut t2290: f32 = 0.0;
    let mut t2291: bool = false;
    let mut t2316: f32 = 0.0;
    let mut t2317: f32 = 0.0;
    let mut t2318: f32 = 0.0;
    let mut t2319: f32 = 0.0;
    let mut t2320: f32 = 0.0;
    let mut t2321: bool = false;
    let mut t2346: f32 = 0.0;
    let mut t2347: f32 = 0.0;
    let mut t2348: f32 = 0.0;
    let mut t2349: f32 = 0.0;
    let mut t2350: f32 = 0.0;
    let mut t2351: bool = false;
    let mut t2376: f32 = 0.0;
    let mut t2377: f32 = 0.0;
    let mut t2378: f32 = 0.0;
    let mut t2379: f32 = 0.0;
    let mut t2380: f32 = 0.0;
    let mut t2381: bool = false;
    let mut t2406: f32 = 0.0;
    let mut t2407: f32 = 0.0;
    let mut t2408: f32 = 0.0;
    let mut t2409: f32 = 0.0;
    let mut t2410: f32 = 0.0;
    let mut t2411: bool = false;
    let mut t2436: f32 = 0.0;
    let mut t2437: f32 = 0.0;
    let mut t2438: f32 = 0.0;
    let mut t2439: f32 = 0.0;
    let mut t2440: f32 = 0.0;
    let mut t2441: bool = false;
    let mut t2466: f32 = 0.0;
    let mut t2467: f32 = 0.0;
    let mut t2468: f32 = 0.0;
    let mut t2469: f32 = 0.0;
    let mut t2470: f32 = 0.0;
    let mut t2471: bool = false;
    t1984 = terrain.height(origin[0], origin[2]);
    t1985 = (axis[0] * 1.0_f32);
    t1986 = (axis[1] * 0.0_f32);
    t1987 = (0.0_f32 * axis[0]);
    t1988 = (0.0_f32 * axis[1]);
    t1989 = (t1986 - t1985);
    t1990 = (axis[2] * 1.0_f32);
    t1991 = (axis[2] * 0.0_f32);
    t1992 = (t1990 - t1988);
    t1993 = (t1987 - t1991);
    t1994 = (t1992 * t1992);
    t1995 = (t1993 * t1993);
    t1996 = (t1995 + t1994);
    t1997 = (t1989 * t1989);
    t1998 = (t1996 + t1997);
    t1999 = sqrt(t1998);
    t2000 = (t1999 + 0.0010000000474974513_f32);
    t2001 = (t1992 / t2000);
    t2002 = (t1993 / t2000);
    t2003 = (t1989 / t2000);
    t2004 = (t2002 * axis[0]);
    t2005 = (t2001 * axis[1]);
    t2006 = (t2001 * axis[2]);
    t2007 = (t2002 * axis[2]);
    t2008 = (t2004 - t2005);
    t2009 = (t2003 * axis[1]);
    t2010 = (t2003 * axis[0]);
    t2011 = (t2009 - t2007);
    t2012 = (t2006 - t2010);
    t2013 = (axis[0] * 1.399999976158142_f32);
    t2014 = (axis[1] * 1.399999976158142_f32);
    t2015 = (axis[2] * 1.399999976158142_f32);
    t2016 = (origin[0] - t2013);
    t2017 = (t1984 - t2014);
    t2018 = (origin[2] - t2015);
    t2019 = (t2016 - 0.0_f32);
    t2020 = (t2017 - 0.0_f32);
    t2021 = (t2018 - 0.0_f32);
    t2022 = (axis[0] * 0.699999988079071_f32);
    t2023 = (axis[1] * 0.699999988079071_f32);
    t2024 = (axis[2] * 0.699999988079071_f32);
    t2025 = (t2011 * 0.5_f32);
    t2026 = (t2012 * 0.5_f32);
    t2027 = (t2008 * 0.5_f32);
    t2028 = (t2025 + origin[0]);
    t2029 = (t2026 + t1984);
    t2030 = (t2027 + origin[2]);
    t2031 = (t2028 - t2022);
    t2032 = (t2029 - t2023);
    t2033 = (t2030 - t2024);
    t2034 = (t2031 - 0.0_f32);
    t2035 = (t2032 - 0.0_f32);
    t2036 = (t2033 - 0.0_f32);
    t2037 = (axis[0] * 0.20000000298023224_f32);
    t2038 = (axis[1] * 0.20000000298023224_f32);
    t2039 = (axis[2] * 0.20000000298023224_f32);
    t2040 = (t2011 * 0.550000011920929_f32);
    t2041 = (t2012 * 0.550000011920929_f32);
    t2042 = (t2008 * 0.550000011920929_f32);
    t2043 = (t2040 + origin[0]);
    t2044 = (t2041 + t1984);
    t2045 = (t2042 + origin[2]);
    t2046 = (t2043 - t2037);
    t2047 = (t2044 - t2038);
    t2048 = (t2045 - t2039);
    t2049 = (t2046 - 0.0_f32);
    t2050 = (t2047 - 0.0_f32);
    t2051 = (t2048 - 0.0_f32);
    t2052 = (axis[0] * 0.6000000238418579_f32);
    t2053 = (axis[1] * 0.6000000238418579_f32);
    t2054 = (axis[2] * 0.6000000238418579_f32);
    t2055 = (t2011 * 0.44999998807907104_f32);
    t2056 = (t2012 * 0.44999998807907104_f32);
    t2057 = (t2008 * 0.44999998807907104_f32);
    t2058 = (t2055 + origin[0]);
    t2059 = (t2056 + t1984);
    t2060 = (t2057 + origin[2]);
    t2061 = (t2052 + t2058);
    t2062 = (t2053 + t2059);
    t2063 = (t2054 + t2060);
    t2064 = (t2061 - 0.0_f32);
    t2065 = (t2062 - 0.0_f32);
    t2066 = (t2063 - 0.0_f32);
    t2067 = (axis[0] * 1.5_f32);
    t2068 = (axis[1] * 1.5_f32);
    t2069 = (axis[2] * 1.5_f32);
    t2070 = (t2067 + origin[0]);
    t2071 = (t2068 + t1984);
    t2072 = (t2069 + origin[2]);
    t2073 = (t2070 - 0.0_f32);
    t2074 = (t2071 - 0.0_f32);
    t2075 = (t2072 - 0.0_f32);
    t2076 = (axis[0] * 1.0_f32);
    t2077 = (axis[1] * 1.0_f32);
    t2078 = (axis[2] * 1.0_f32);
    t2079 = (t2001 * 1.2000000476837158_f32);
    t2080 = (t2002 * 1.2000000476837158_f32);
    t2081 = (t2003 * 1.2000000476837158_f32);
    t2082 = (origin[0] - t2079);
    t2083 = (t1984 - t2080);
    t2084 = (origin[2] - t2081);
    t2085 = (t2082 - t2076);
    t2086 = (t2083 - t2077);
    t2087 = (t2084 - t2078);
    t2088 = (t2085 - 0.0_f32);
    t2089 = (t2086 - 0.0_f32);
    t2090 = (t2087 - 0.0_f32);
    t2091 = (t2011 * 0.5_f32);
    t2092 = (t2012 * 0.5_f32);
    t2093 = (t2008 * 0.5_f32);
    t2094 = (t2001 * 0.699999988079071_f32);
    t2095 = (t2002 * 0.699999988079071_f32);
    t2096 = (t2003 * 0.699999988079071_f32);
    t2097 = (origin[0] - t2094);
    t2098 = (t1984 - t2095);
    t2099 = (origin[2] - t2096);
    t2100 = (t2091 + t2097);
    t2101 = (t2092 + t2098);
    t2102 = (t2093 + t2099);
    t2103 = (t2100 - 0.0_f32);
    t2104 = (t2101 - 0.0_f32);
    t2105 = (t2102 - 0.0_f32);
    t2106 = (axis[0] * 1.0_f32);
    t2107 = (axis[1] * 1.0_f32);
    t2108 = (axis[2] * 1.0_f32);
    t2109 = (t2001 * 1.2000000476837158_f32);
    t2110 = (t2002 * 1.2000000476837158_f32);
    t2111 = (t2003 * 1.2000000476837158_f32);
    t2112 = (origin[0] - t2109);
    t2113 = (t1984 - t2110);
    t2114 = (origin[2] - t2111);
    t2115 = (t2106 + t2112);
    t2116 = (t2107 + t2113);
    t2117 = (t2108 + t2114);
    t2118 = (t2115 - 0.0_f32);
    t2119 = (t2116 - 0.0_f32);
    t2120 = (t2117 - 0.0_f32);
    t2121 = (axis[0] * 1.0_f32);
    t2122 = (axis[1] * 1.0_f32);
    t2123 = (axis[2] * 1.0_f32);
    t2124 = (t2001 * 1.100000023841858_f32);
    t2125 = (t2002 * 1.100000023841858_f32);
    t2126 = (t2003 * 1.100000023841858_f32);
    t2127 = (t2124 + origin[0]);
    t2128 = (t2125 + t1984);
    t2129 = (t2126 + origin[2]);
    t2130 = (t2127 - t2121);
    t2131 = (t2128 - t2122);
    t2132 = (t2129 - t2123);
    t2133 = (t2130 - 0.0_f32);
    t2134 = (t2131 - 0.0_f32);
    t2135 = (t2132 - 0.0_f32);
    t2136 = (t2011 * 0.5_f32);
    t2137 = (t2012 * 0.5_f32);
    t2138 = (t2008 * 0.5_f32);
    t2139 = (t2001 * 0.6000000238418579_f32);
    t2140 = (t2002 * 0.6000000238418579_f32);
    t2141 = (t2003 * 0.6000000238418579_f32);
    t2142 = (t2139 + origin[0]);
    t2143 = (t2140 + t1984);
    t2144 = (t2141 + origin[2]);
    t2145 = (t2136 + t2142);
    t2146 = (t2137 + t2143);
    t2147 = (t2138 + t2144);
    t2148 = (t2145 - 0.0_f32);
    t2149 = (t2146 - 0.0_f32);
    t2150 = (t2147 - 0.0_f32);
    t2151 = (axis[0] * 1.0_f32);
    t2152 = (axis[1] * 1.0_f32);
    t2153 = (axis[2] * 1.0_f32);
    t2154 = (t2001 * 1.2999999523162842_f32);
    t2155 = (t2002 * 1.2999999523162842_f32);
    t2156 = (t2003 * 1.2999999523162842_f32);
    t2157 = (t2154 + origin[0]);
    t2158 = (t2155 + t1984);
    t2159 = (t2156 + origin[2]);
    t2160 = (t2151 + t2157);
    t2161 = (t2152 + t2158);
    t2162 = (t2153 + t2159);
    t2163 = (t2160 - 0.0_f32);
    t2164 = (t2161 - 0.0_f32);
    t2165 = (t2162 - 0.0_f32);
    t2166 = (t2020 * 0.0_f32);
    t2167 = (t2019 * 0.0_f32);
    t2168 = (t2167 + t2166);
    t2169 = (t2021 * 0.0_f32);
    t2170 = (t2168 + t2169);
    t2171 = !(t2170 > 9.999999747378752e-05_f32);
    if t2171 {
    } else {
    }
    t2196 = (t2035 * 0.0_f32);
    t2197 = (t2034 * 0.0_f32);
    t2198 = (t2197 + t2196);
    t2199 = (t2036 * 0.0_f32);
    t2200 = (t2198 + t2199);
    t2201 = !(t2200 > 9.999999747378752e-05_f32);
    if t2201 {
    } else {
    }
    t2226 = (t2050 * 0.0_f32);
    t2227 = (t2049 * 0.0_f32);
    t2228 = (t2227 + t2226);
    t2229 = (t2051 * 0.0_f32);
    t2230 = (t2228 + t2229);
    t2231 = !(t2230 > 9.999999747378752e-05_f32);
    if t2231 {
    } else {
    }
    t2256 = (t2065 * 0.0_f32);
    t2257 = (t2064 * 0.0_f32);
    t2258 = (t2257 + t2256);
    t2259 = (t2066 * 0.0_f32);
    t2260 = (t2258 + t2259);
    t2261 = !(t2260 > 9.999999747378752e-05_f32);
    if t2261 {
    } else {
    }
    t2286 = (t2074 * 0.0_f32);
    t2287 = (t2073 * 0.0_f32);
    t2288 = (t2287 + t2286);
    t2289 = (t2075 * 0.0_f32);
    t2290 = (t2288 + t2289);
    t2291 = !(t2290 > 9.999999747378752e-05_f32);
    if t2291 {
    } else {
    }
    t2316 = (t2089 * 0.0_f32);
    t2317 = (t2088 * 0.0_f32);
    t2318 = (t2317 + t2316);
    t2319 = (t2090 * 0.0_f32);
    t2320 = (t2318 + t2319);
    t2321 = !(t2320 > 9.999999747378752e-05_f32);
    if t2321 {
    } else {
    }
    t2346 = (t2104 * 0.0_f32);
    t2347 = (t2103 * 0.0_f32);
    t2348 = (t2347 + t2346);
    t2349 = (t2105 * 0.0_f32);
    t2350 = (t2348 + t2349);
    t2351 = !(t2350 > 9.999999747378752e-05_f32);
    if t2351 {
    } else {
    }
    t2376 = (t2119 * 0.0_f32);
    t2377 = (t2118 * 0.0_f32);
    t2378 = (t2377 + t2376);
    t2379 = (t2120 * 0.0_f32);
    t2380 = (t2378 + t2379);
    t2381 = !(t2380 > 9.999999747378752e-05_f32);
    if t2381 {
    } else {
    }
    t2406 = (t2134 * 0.0_f32);
    t2407 = (t2133 * 0.0_f32);
    t2408 = (t2407 + t2406);
    t2409 = (t2135 * 0.0_f32);
    t2410 = (t2408 + t2409);
    t2411 = !(t2410 > 9.999999747378752e-05_f32);
    if t2411 {
    } else {
    }
    t2436 = (t2149 * 0.0_f32);
    t2437 = (t2148 * 0.0_f32);
    t2438 = (t2437 + t2436);
    t2439 = (t2150 * 0.0_f32);
    t2440 = (t2438 + t2439);
    t2441 = !(t2440 > 9.999999747378752e-05_f32);
    if t2441 {
    } else {
    }
    t2466 = (t2164 * 0.0_f32);
    t2467 = (t2163 * 0.0_f32);
    t2468 = (t2467 + t2466);
    t2469 = (t2165 * 0.0_f32);
    t2470 = (t2468 + t2469);
    t2471 = !(t2470 > 9.999999747378752e-05_f32);
    if t2471 {
    } else {
    }
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 1,
        points: vec![
            [t2034, t2035, t2036],
            [t2088, t2089, t2090],
            [t2019, t2020, t2021],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 1,
        points: vec![
            [t2103, t2104, t2105],
            [t2088, t2089, t2090],
            [t2034, t2035, t2036],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 1,
        points: vec![
            [t2049, t2050, t2051],
            [t2103, t2104, t2105],
            [t2034, t2035, t2036],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 1,
        points: vec![
            [t2064, t2065, t2066],
            [t2103, t2104, t2105],
            [t2049, t2050, t2051],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 1,
        points: vec![
            [t2118, t2119, t2120],
            [t2103, t2104, t2105],
            [t2064, t2065, t2066],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 1,
        points: vec![
            [t2073, t2074, t2075],
            [t2118, t2119, t2120],
            [t2064, t2065, t2066],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 1,
        points: vec![
            [t2088, t2089, t2090],
            [t2103, t2104, t2105],
            [t2118, t2119, t2120],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 1,
        points: vec![
            [t2019, t2020, t2021],
            [t2133, t2134, t2135],
            [t2034, t2035, t2036],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 1,
        points: vec![
            [t2034, t2035, t2036],
            [t2133, t2134, t2135],
            [t2148, t2149, t2150],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 1,
        points: vec![
            [t2034, t2035, t2036],
            [t2148, t2149, t2150],
            [t2049, t2050, t2051],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 1,
        points: vec![
            [t2049, t2050, t2051],
            [t2148, t2149, t2150],
            [t2064, t2065, t2066],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 1,
        points: vec![
            [t2064, t2065, t2066],
            [t2148, t2149, t2150],
            [t2163, t2164, t2165],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 1,
        points: vec![
            [t2064, t2065, t2066],
            [t2163, t2164, t2165],
            [t2073, t2074, t2075],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 1,
        points: vec![
            [t2163, t2164, t2165],
            [t2148, t2149, t2150],
            [t2133, t2134, t2135],
        ],
    });
}

pub fn kind_10(
    kind: u8,
    terrain: &Terrain,
    origin: V3,
    axis: V3,
    water: f32,
    rng: &mut RandomState,
    out: &mut Vec<Primitive>,
) {
    let mut t2496: f32 = 0.0;
    let mut t2498: f32 = 0.0;
    let mut t2499: f32 = 0.0;
    let mut t2501: f32 = 0.0;
    let mut t2502: f32 = 0.0;
    let mut t2504: f32 = 0.0;
    let mut t2505: f32 = 0.0;
    let mut t2507: f32 = 0.0;
    let mut t2508: f32 = 0.0;
    let mut t2509: f32 = 0.0;
    let mut t2510: f32 = 0.0;
    let mut t2511: f32 = 0.0;
    let mut t2512: f32 = 0.0;
    let mut t2513: f32 = 0.0;
    let mut t2514: f32 = 0.0;
    let mut t2515: f32 = 0.0;
    let mut t2516: f32 = 0.0;
    let mut t2517: f32 = 0.0;
    let mut t2518: f32 = 0.0;
    let mut t2519: f32 = 0.0;
    let mut t2520: f32 = 0.0;
    let mut t2521: f32 = 0.0;
    let mut t2522: f32 = 0.0;
    let mut t2523: f32 = 0.0;
    let mut t2524: f32 = 0.0;
    let mut t2525: f32 = 0.0;
    let mut t2526: f32 = 0.0;
    let mut t2527: f32 = 0.0;
    let mut t2528: f32 = 0.0;
    let mut t2529: f32 = 0.0;
    let mut t2530: f32 = 0.0;
    let mut t2531: f32 = 0.0;
    let mut t2532: f32 = 0.0;
    let mut t2533: f32 = 0.0;
    let mut t2534: f32 = 0.0;
    let mut t2535: f32 = 0.0;
    let mut t2536: f32 = 0.0;
    let mut t2537: f32 = 0.0;
    let mut t2538: f32 = 0.0;
    let mut t2539: f32 = 0.0;
    let mut t2540: f32 = 0.0;
    let mut t2541: f32 = 0.0;
    let mut t2542: f32 = 0.0;
    let mut t2543: f32 = 0.0;
    let mut t2544: f32 = 0.0;
    let mut t2545: f32 = 0.0;
    let mut t2546: f32 = 0.0;
    let mut t2547: f32 = 0.0;
    let mut t2548: f32 = 0.0;
    let mut t2549: f32 = 0.0;
    let mut t2550: f32 = 0.0;
    let mut t2551: f32 = 0.0;
    let mut t2552: f32 = 0.0;
    let mut t2553: f32 = 0.0;
    let mut t2554: f32 = 0.0;
    let mut t2555: f32 = 0.0;
    let mut t2556: f32 = 0.0;
    let mut t2557: f32 = 0.0;
    let mut t2558: f32 = 0.0;
    let mut t2559: f32 = 0.0;
    let mut t2560: f32 = 0.0;
    let mut t2561: f32 = 0.0;
    let mut t2562: f32 = 0.0;
    let mut t2563: f32 = 0.0;
    let mut t2564: f32 = 0.0;
    let mut t2565: f32 = 0.0;
    let mut t2566: f32 = 0.0;
    let mut t2567: f32 = 0.0;
    let mut t2568: f32 = 0.0;
    let mut t2569: f32 = 0.0;
    let mut t2570: f32 = 0.0;
    let mut t2571: f32 = 0.0;
    let mut t2572: f32 = 0.0;
    let mut t2573: f32 = 0.0;
    let mut t2574: f32 = 0.0;
    let mut t2575: f32 = 0.0;
    let mut t2576: f32 = 0.0;
    let mut t2577: f32 = 0.0;
    let mut t2578: f32 = 0.0;
    let mut t2579: f32 = 0.0;
    let mut t2580: f32 = 0.0;
    let mut t2581: f32 = 0.0;
    let mut t2582: f32 = 0.0;
    let mut t2583: f32 = 0.0;
    let mut t2584: f32 = 0.0;
    let mut t2585: f32 = 0.0;
    let mut t2586: f32 = 0.0;
    let mut t2587: f32 = 0.0;
    let mut t2588: f32 = 0.0;
    let mut t2589: f32 = 0.0;
    let mut t2590: f32 = 0.0;
    let mut t2591: f32 = 0.0;
    let mut t2592: f32 = 0.0;
    let mut t2593: f32 = 0.0;
    let mut t2594: f32 = 0.0;
    let mut t2595: f32 = 0.0;
    let mut t2596: f32 = 0.0;
    let mut t2597: f32 = 0.0;
    let mut t2598: f32 = 0.0;
    let mut t2599: f32 = 0.0;
    let mut t2600: f32 = 0.0;
    let mut t2601: f32 = 0.0;
    let mut t2602: f32 = 0.0;
    let mut t2603: f32 = 0.0;
    let mut t2604: f32 = 0.0;
    let mut t2605: f32 = 0.0;
    let mut t2606: f32 = 0.0;
    let mut t2607: f32 = 0.0;
    let mut t2608: f32 = 0.0;
    let mut t2609: f32 = 0.0;
    let mut t2610: f32 = 0.0;
    let mut t2611: f32 = 0.0;
    let mut t2612: f32 = 0.0;
    let mut t2613: f32 = 0.0;
    let mut t2614: f32 = 0.0;
    let mut t2615: f32 = 0.0;
    let mut t2616: f32 = 0.0;
    let mut t2617: f32 = 0.0;
    let mut t2618: f32 = 0.0;
    let mut t2619: f32 = 0.0;
    let mut t2620: f32 = 0.0;
    let mut t2621: f32 = 0.0;
    let mut t2622: f32 = 0.0;
    let mut t2623: f32 = 0.0;
    let mut t2624: f32 = 0.0;
    let mut t2625: f32 = 0.0;
    let mut t2626: f32 = 0.0;
    let mut t2627: f32 = 0.0;
    let mut t2628: f32 = 0.0;
    let mut t2629: f32 = 0.0;
    let mut t2630: f32 = 0.0;
    let mut t2631: f32 = 0.0;
    let mut t2632: f32 = 0.0;
    let mut t2633: f32 = 0.0;
    let mut t2634: f32 = 0.0;
    let mut t2635: f32 = 0.0;
    let mut t2636: f32 = 0.0;
    let mut t2637: f32 = 0.0;
    let mut t2638: f32 = 0.0;
    let mut t2639: f32 = 0.0;
    let mut t2640: f32 = 0.0;
    let mut t2641: f32 = 0.0;
    let mut t2642: f32 = 0.0;
    let mut t2643: f32 = 0.0;
    let mut t2644: f32 = 0.0;
    let mut t2645: f32 = 0.0;
    let mut t2646: f32 = 0.0;
    let mut t2647: f32 = 0.0;
    let mut t2648: f32 = 0.0;
    let mut t2649: f32 = 0.0;
    let mut t2650: f32 = 0.0;
    let mut t2651: f32 = 0.0;
    let mut t2652: f32 = 0.0;
    let mut t2653: f32 = 0.0;
    let mut t2654: f32 = 0.0;
    let mut t2655: f32 = 0.0;
    let mut t2656: f32 = 0.0;
    let mut t2657: f32 = 0.0;
    let mut t2658: f32 = 0.0;
    let mut t2659: f32 = 0.0;
    let mut t2660: f32 = 0.0;
    let mut t2661: f32 = 0.0;
    let mut t2662: f32 = 0.0;
    let mut t2663: f32 = 0.0;
    let mut t2664: f32 = 0.0;
    let mut t2665: f32 = 0.0;
    let mut t2666: f32 = 0.0;
    let mut t2667: f32 = 0.0;
    let mut t2668: f32 = 0.0;
    let mut t2669: f32 = 0.0;
    let mut t2670: f32 = 0.0;
    let mut t2671: f32 = 0.0;
    let mut t2672: f32 = 0.0;
    let mut t2673: f32 = 0.0;
    let mut t2674: f32 = 0.0;
    let mut t2675: f32 = 0.0;
    let mut t2676: f32 = 0.0;
    let mut t2677: f32 = 0.0;
    let mut t2678: f32 = 0.0;
    let mut t2679: f32 = 0.0;
    let mut t2680: f32 = 0.0;
    let mut t2681: f32 = 0.0;
    let mut t2682: f32 = 0.0;
    let mut t2683: f32 = 0.0;
    let mut t2684: f32 = 0.0;
    let mut t2685: f32 = 0.0;
    let mut t2686: f32 = 0.0;
    let mut t2687: f32 = 0.0;
    let mut t2688: f32 = 0.0;
    let mut t2689: f32 = 0.0;
    let mut t2690: f32 = 0.0;
    let mut t2691: f32 = 0.0;
    let mut t2692: f32 = 0.0;
    let mut t2693: f32 = 0.0;
    let mut t2694: f32 = 0.0;
    let mut t2695: f32 = 0.0;
    let mut t2696: f32 = 0.0;
    let mut t2697: f32 = 0.0;
    let mut t2698: f32 = 0.0;
    let mut t2699: f32 = 0.0;
    let mut t2700: f32 = 0.0;
    let mut t2701: f32 = 0.0;
    let mut t2702: f32 = 0.0;
    let mut t2703: f32 = 0.0;
    let mut t2704: f32 = 0.0;
    let mut t2705: f32 = 0.0;
    let mut t2706: f32 = 0.0;
    let mut t2707: f32 = 0.0;
    let mut t2708: f32 = 0.0;
    let mut t2709: f32 = 0.0;
    let mut t2710: f32 = 0.0;
    let mut t2711: f32 = 0.0;
    let mut t2712: f32 = 0.0;
    let mut t2713: f32 = 0.0;
    let mut t2714: f32 = 0.0;
    let mut t2715: f32 = 0.0;
    let mut t2716: f32 = 0.0;
    let mut t2717: f32 = 0.0;
    let mut t2718: f32 = 0.0;
    let mut t2719: f32 = 0.0;
    let mut t2720: f32 = 0.0;
    let mut t2721: f32 = 0.0;
    let mut t2722: f32 = 0.0;
    let mut t2723: f32 = 0.0;
    let mut t2724: f32 = 0.0;
    let mut t2725: f32 = 0.0;
    let mut t2726: f32 = 0.0;
    let mut t2727: f32 = 0.0;
    let mut t2728: f32 = 0.0;
    let mut t2729: f32 = 0.0;
    let mut t2730: f32 = 0.0;
    let mut t2731: f32 = 0.0;
    let mut t2732: f32 = 0.0;
    let mut t2733: f32 = 0.0;
    let mut t2734: f32 = 0.0;
    let mut t2735: f32 = 0.0;
    let mut t2736: f32 = 0.0;
    let mut t2737: f32 = 0.0;
    let mut t2738: f32 = 0.0;
    let mut t2739: f32 = 0.0;
    let mut t2740: f32 = 0.0;
    let mut t2741: f32 = 0.0;
    let mut t2742: f32 = 0.0;
    let mut t2743: f32 = 0.0;
    let mut t2744: f32 = 0.0;
    let mut t2745: f32 = 0.0;
    let mut t2746: f32 = 0.0;
    let mut t2747: f32 = 0.0;
    let mut t2748: f32 = 0.0;
    let mut t2749: f32 = 0.0;
    let mut t2750: f32 = 0.0;
    let mut t2751: f32 = 0.0;
    let mut t2752: f32 = 0.0;
    let mut t2753: f32 = 0.0;
    let mut t2754: f32 = 0.0;
    let mut t2755: f32 = 0.0;
    let mut t2756: f32 = 0.0;
    let mut t2757: f32 = 0.0;
    let mut t2758: f32 = 0.0;
    let mut t2759: f32 = 0.0;
    let mut t2760: f32 = 0.0;
    let mut t2761: f32 = 0.0;
    let mut t2762: f32 = 0.0;
    let mut t2763: f32 = 0.0;
    let mut t2764: f32 = 0.0;
    let mut t2765: f32 = 0.0;
    let mut t2766: f32 = 0.0;
    let mut t2767: f32 = 0.0;
    let mut t2768: f32 = 0.0;
    let mut t2769: f32 = 0.0;
    let mut t2770: f32 = 0.0;
    let mut t2771: f32 = 0.0;
    let mut t2772: f32 = 0.0;
    let mut t2773: f32 = 0.0;
    let mut t2774: f32 = 0.0;
    let mut t2775: f32 = 0.0;
    let mut t2776: f32 = 0.0;
    let mut t2777: f32 = 0.0;
    let mut t2778: f32 = 0.0;
    let mut t2779: f32 = 0.0;
    let mut t2780: f32 = 0.0;
    let mut t2781: f32 = 0.0;
    let mut t2782: f32 = 0.0;
    let mut t2783: f32 = 0.0;
    let mut t2784: f32 = 0.0;
    let mut t2785: f32 = 0.0;
    let mut t2786: f32 = 0.0;
    let mut t2787: f32 = 0.0;
    let mut t2788: f32 = 0.0;
    let mut t2789: f32 = 0.0;
    let mut t2790: f32 = 0.0;
    let mut t2791: f32 = 0.0;
    let mut t2792: f32 = 0.0;
    let mut t2793: f32 = 0.0;
    let mut t2794: f32 = 0.0;
    let mut t2795: f32 = 0.0;
    let mut t2796: f32 = 0.0;
    let mut t2797: f32 = 0.0;
    let mut t2798: f32 = 0.0;
    let mut t2799: f32 = 0.0;
    let mut t2800: f32 = 0.0;
    let mut t2801: f32 = 0.0;
    let mut t2802: f32 = 0.0;
    let mut t2803: f32 = 0.0;
    let mut t2804: f32 = 0.0;
    let mut t2805: f32 = 0.0;
    let mut t2806: f32 = 0.0;
    let mut t2807: f32 = 0.0;
    let mut t2808: f32 = 0.0;
    let mut t2809: bool = false;
    let mut t2834: f32 = 0.0;
    let mut t2835: f32 = 0.0;
    let mut t2836: f32 = 0.0;
    let mut t2837: f32 = 0.0;
    let mut t2838: f32 = 0.0;
    let mut t2839: bool = false;
    let mut t2864: f32 = 0.0;
    let mut t2865: f32 = 0.0;
    let mut t2866: f32 = 0.0;
    let mut t2867: f32 = 0.0;
    let mut t2868: f32 = 0.0;
    let mut t2869: bool = false;
    let mut t2894: f32 = 0.0;
    let mut t2895: f32 = 0.0;
    let mut t2896: f32 = 0.0;
    let mut t2897: f32 = 0.0;
    let mut t2898: f32 = 0.0;
    let mut t2899: bool = false;
    let mut t2924: f32 = 0.0;
    let mut t2925: f32 = 0.0;
    let mut t2926: f32 = 0.0;
    let mut t2927: f32 = 0.0;
    let mut t2928: f32 = 0.0;
    let mut t2929: bool = false;
    let mut t2954: f32 = 0.0;
    let mut t2955: f32 = 0.0;
    let mut t2956: f32 = 0.0;
    let mut t2957: f32 = 0.0;
    let mut t2958: f32 = 0.0;
    let mut t2959: bool = false;
    let mut t2984: f32 = 0.0;
    let mut t2985: f32 = 0.0;
    let mut t2986: f32 = 0.0;
    let mut t2987: f32 = 0.0;
    let mut t2988: f32 = 0.0;
    let mut t2989: bool = false;
    let mut t3014: f32 = 0.0;
    let mut t3015: f32 = 0.0;
    let mut t3016: f32 = 0.0;
    let mut t3017: f32 = 0.0;
    let mut t3018: f32 = 0.0;
    let mut t3019: bool = false;
    let mut t3044: f32 = 0.0;
    let mut t3045: f32 = 0.0;
    let mut t3046: f32 = 0.0;
    let mut t3047: f32 = 0.0;
    let mut t3048: f32 = 0.0;
    let mut t3049: bool = false;
    let mut t3074: f32 = 0.0;
    let mut t3075: f32 = 0.0;
    let mut t3076: f32 = 0.0;
    let mut t3077: f32 = 0.0;
    let mut t3078: f32 = 0.0;
    let mut t3079: bool = false;
    let mut t3104: f32 = 0.0;
    let mut t3105: f32 = 0.0;
    let mut t3106: f32 = 0.0;
    let mut t3107: f32 = 0.0;
    let mut t3108: f32 = 0.0;
    let mut t3109: bool = false;
    let mut t3134: f32 = 0.0;
    let mut t3135: f32 = 0.0;
    let mut t3136: f32 = 0.0;
    let mut t3137: f32 = 0.0;
    let mut t3138: f32 = 0.0;
    let mut t3139: bool = false;
    let mut t3164: f32 = 0.0;
    let mut t3165: f32 = 0.0;
    let mut t3166: f32 = 0.0;
    let mut t3167: f32 = 0.0;
    let mut t3168: f32 = 0.0;
    let mut t3169: bool = false;
    let mut t3194: f32 = 0.0;
    let mut t3195: f32 = 0.0;
    let mut t3196: f32 = 0.0;
    let mut t3197: f32 = 0.0;
    let mut t3198: f32 = 0.0;
    let mut t3199: bool = false;
    let mut t3224: f32 = 0.0;
    let mut t3225: f32 = 0.0;
    let mut t3226: f32 = 0.0;
    let mut t3227: f32 = 0.0;
    let mut t3228: f32 = 0.0;
    let mut t3229: bool = false;
    let mut t3254: f32 = 0.0;
    let mut t3255: f32 = 0.0;
    let mut t3256: f32 = 0.0;
    let mut t3257: f32 = 0.0;
    let mut t3258: f32 = 0.0;
    let mut t3259: bool = false;
    t2496 = (axis[0] * 0.699999988079071_f32);
    t2498 = (axis[2] * 0.699999988079071_f32);
    t2499 = (t2496 + origin[0]);
    t2501 = (t2498 + origin[2]);
    t2502 = (axis[0] * 0.699999988079071_f32);
    t2504 = (axis[2] * 0.699999988079071_f32);
    t2505 = (origin[0] - t2502);
    t2507 = (origin[2] - t2504);
    t2508 = terrain.height(t2499, t2501);
    t2509 = terrain.height(t2505, t2507);
    t2510 = (t2508 - t2509);
    t2511 = (t2510 / 1.399999976158142_f32);
    t2512 = (t2511 * t2511);
    t2513 = (axis[0] * axis[0]);
    t2514 = (axis[2] * axis[2]);
    t2515 = (t2512 + t2513);
    t2516 = (t2515 + t2514);
    t2517 = sqrt(t2516);
    t2518 = (t2517 + 0.0010000000474974513_f32);
    t2519 = (axis[0] / t2518);
    t2520 = (t2511 / t2518);
    t2521 = (axis[2] / t2518);
    t2522 = (t2509 + t2508);
    t2523 = (t2522 * 0.5_f32);
    t2524 = (t2520 * 0.0_f32);
    t2525 = (t2519 * 1.0_f32);
    t2526 = (0.0_f32 * t2519);
    t2527 = (t2524 - t2525);
    t2528 = (0.0_f32 * t2520);
    t2529 = (t2521 * 0.0_f32);
    t2530 = (t2521 * 1.0_f32);
    t2531 = (t2526 - t2529);
    t2532 = (t2530 - t2528);
    t2533 = (t2532 * t2532);
    t2534 = (t2531 * t2531);
    t2535 = (t2534 + t2533);
    t2536 = (t2527 * t2527);
    t2537 = (t2535 + t2536);
    t2538 = sqrt(t2537);
    t2539 = (t2538 + 0.0010000000474974513_f32);
    t2540 = (t2532 / t2539);
    t2541 = (t2531 / t2539);
    t2542 = (t2527 / t2539);
    t2543 = (t2541 * t2519);
    t2544 = (t2540 * t2520);
    t2545 = (t2540 * t2521);
    t2546 = (t2541 * t2521);
    t2547 = (t2543 - t2544);
    t2548 = (t2542 * t2520);
    t2549 = (t2542 * t2519);
    t2550 = (t2548 - t2546);
    t2551 = (t2545 - t2549);
    t2552 = (t2519 * 0.699999988079071_f32);
    t2553 = (t2520 * 0.699999988079071_f32);
    t2554 = (t2521 * 0.699999988079071_f32);
    t2555 = (origin[0] - t2552);
    t2556 = (t2523 - t2553);
    t2557 = (origin[2] - t2554);
    t2558 = (t2555 - 0.0_f32);
    t2559 = (t2556 - 0.0_f32);
    t2560 = (t2557 - 0.0_f32);
    t2561 = (t2519 * 0.5699999928474426_f32);
    t2562 = (t2520 * 0.5699999928474426_f32);
    t2563 = (t2521 * 0.5699999928474426_f32);
    t2564 = (t2550 * 0.5099999904632568_f32);
    t2565 = (t2551 * 0.5099999904632568_f32);
    t2566 = (t2547 * 0.5099999904632568_f32);
    t2567 = (t2564 + origin[0]);
    t2568 = (t2565 + t2523);
    t2569 = (t2566 + origin[2]);
    t2570 = (t2567 - t2561);
    t2571 = (t2568 - t2562);
    t2572 = (t2569 - t2563);
    t2573 = (t2570 - 0.0_f32);
    t2574 = (t2571 - 0.0_f32);
    t2575 = (t2572 - 0.0_f32);
    t2576 = (t2519 * 0.2199999988079071_f32);
    t2577 = (t2520 * 0.2199999988079071_f32);
    t2578 = (t2521 * 0.2199999988079071_f32);
    t2579 = (t2550 * 0.7699999809265137_f32);
    t2580 = (t2551 * 0.7699999809265137_f32);
    t2581 = (t2547 * 0.7699999809265137_f32);
    t2582 = (t2579 + origin[0]);
    t2583 = (t2580 + t2523);
    t2584 = (t2581 + origin[2]);
    t2585 = (t2582 - t2576);
    t2586 = (t2583 - t2577);
    t2587 = (t2584 - t2578);
    t2588 = (t2585 - 0.0_f32);
    t2589 = (t2586 - 0.0_f32);
    t2590 = (t2587 - 0.0_f32);
    t2591 = (t2519 * 0.2199999988079071_f32);
    t2592 = (t2520 * 0.2199999988079071_f32);
    t2593 = (t2521 * 0.2199999988079071_f32);
    t2594 = (t2550 * 0.7699999809265137_f32);
    t2595 = (t2551 * 0.7699999809265137_f32);
    t2596 = (t2547 * 0.7699999809265137_f32);
    t2597 = (t2594 + origin[0]);
    t2598 = (t2595 + t2523);
    t2599 = (t2596 + origin[2]);
    t2600 = (t2591 + t2597);
    t2601 = (t2592 + t2598);
    t2602 = (t2593 + t2599);
    t2603 = (t2600 - 0.0_f32);
    t2604 = (t2601 - 0.0_f32);
    t2605 = (t2602 - 0.0_f32);
    t2606 = (t2519 * 0.5699999928474426_f32);
    t2607 = (t2520 * 0.5699999928474426_f32);
    t2608 = (t2521 * 0.5699999928474426_f32);
    t2609 = (t2550 * 0.5099999904632568_f32);
    t2610 = (t2551 * 0.5099999904632568_f32);
    t2611 = (t2547 * 0.5099999904632568_f32);
    t2612 = (t2609 + origin[0]);
    t2613 = (t2610 + t2523);
    t2614 = (t2611 + origin[2]);
    t2615 = (t2606 + t2612);
    t2616 = (t2607 + t2613);
    t2617 = (t2608 + t2614);
    t2618 = (t2615 - 0.0_f32);
    t2619 = (t2616 - 0.0_f32);
    t2620 = (t2617 - 0.0_f32);
    t2621 = (t2519 * 0.699999988079071_f32);
    t2622 = (t2520 * 0.699999988079071_f32);
    t2623 = (t2521 * 0.699999988079071_f32);
    t2624 = (t2621 + origin[0]);
    t2625 = (t2622 + t2523);
    t2626 = (t2623 + origin[2]);
    t2627 = (t2624 - 0.0_f32);
    t2628 = (t2625 - 0.0_f32);
    t2629 = (t2626 - 0.0_f32);
    t2630 = (t2519 * 0.4000000059604645_f32);
    t2631 = (t2520 * 0.4000000059604645_f32);
    t2632 = (t2521 * 0.4000000059604645_f32);
    t2633 = (t2540 * 0.3499999940395355_f32);
    t2634 = (t2541 * 0.3499999940395355_f32);
    t2635 = (t2542 * 0.3499999940395355_f32);
    t2636 = (t2633 + origin[0]);
    t2637 = (t2634 + t2523);
    t2638 = (t2635 + origin[2]);
    t2639 = (t2636 - t2630);
    t2640 = (t2637 - t2631);
    t2641 = (t2638 - t2632);
    t2642 = (t2639 - 0.0_f32);
    t2643 = (t2640 - 0.0_f32);
    t2644 = (t2641 - 0.0_f32);
    t2645 = (t2519 * 0.2800000011920929_f32);
    t2646 = (t2520 * 0.2800000011920929_f32);
    t2647 = (t2521 * 0.2800000011920929_f32);
    t2648 = (t2550 * 0.3799999952316284_f32);
    t2649 = (t2551 * 0.3799999952316284_f32);
    t2650 = (t2547 * 0.3799999952316284_f32);
    t2651 = (t2540 * 0.3499999940395355_f32);
    t2652 = (t2541 * 0.3499999940395355_f32);
    t2653 = (t2542 * 0.3499999940395355_f32);
    t2654 = (t2651 + origin[0]);
    t2655 = (t2652 + t2523);
    t2656 = (t2653 + origin[2]);
    t2657 = (t2648 + t2654);
    t2658 = (t2649 + t2655);
    t2659 = (t2650 + t2656);
    t2660 = (t2657 - t2645);
    t2661 = (t2658 - t2646);
    t2662 = (t2659 - t2647);
    t2663 = (t2660 - 0.0_f32);
    t2664 = (t2661 - 0.0_f32);
    t2665 = (t2662 - 0.0_f32);
    t2666 = (t2550 * 0.5_f32);
    t2667 = (t2551 * 0.5_f32);
    t2668 = (t2547 * 0.5_f32);
    t2669 = (t2540 * 0.3499999940395355_f32);
    t2670 = (t2541 * 0.3499999940395355_f32);
    t2671 = (t2542 * 0.3499999940395355_f32);
    t2672 = (t2669 + origin[0]);
    t2673 = (t2670 + t2523);
    t2674 = (t2671 + origin[2]);
    t2675 = (t2666 + t2672);
    t2676 = (t2667 + t2673);
    t2677 = (t2668 + t2674);
    t2678 = (t2675 - 0.0_f32);
    t2679 = (t2676 - 0.0_f32);
    t2680 = (t2677 - 0.0_f32);
    t2681 = (t2519 * 0.2800000011920929_f32);
    t2682 = (t2520 * 0.2800000011920929_f32);
    t2683 = (t2521 * 0.2800000011920929_f32);
    t2684 = (t2550 * 0.3799999952316284_f32);
    t2685 = (t2551 * 0.3799999952316284_f32);
    t2686 = (t2547 * 0.3799999952316284_f32);
    t2687 = (t2540 * 0.3499999940395355_f32);
    t2688 = (t2541 * 0.3499999940395355_f32);
    t2689 = (t2542 * 0.3499999940395355_f32);
    t2690 = (t2687 + origin[0]);
    t2691 = (t2688 + t2523);
    t2692 = (t2689 + origin[2]);
    t2693 = (t2684 + t2690);
    t2694 = (t2685 + t2691);
    t2695 = (t2686 + t2692);
    t2696 = (t2681 + t2693);
    t2697 = (t2682 + t2694);
    t2698 = (t2683 + t2695);
    t2699 = (t2696 - 0.0_f32);
    t2700 = (t2697 - 0.0_f32);
    t2701 = (t2698 - 0.0_f32);
    t2702 = (t2519 * 0.4000000059604645_f32);
    t2703 = (t2520 * 0.4000000059604645_f32);
    t2704 = (t2521 * 0.4000000059604645_f32);
    t2705 = (t2540 * 0.3499999940395355_f32);
    t2706 = (t2541 * 0.3499999940395355_f32);
    t2707 = (t2542 * 0.3499999940395355_f32);
    t2708 = (t2705 + origin[0]);
    t2709 = (t2706 + t2523);
    t2710 = (t2707 + origin[2]);
    t2711 = (t2702 + t2708);
    t2712 = (t2703 + t2709);
    t2713 = (t2704 + t2710);
    t2714 = (t2711 - 0.0_f32);
    t2715 = (t2712 - 0.0_f32);
    t2716 = (t2713 - 0.0_f32);
    t2717 = (t2519 * 0.4000000059604645_f32);
    t2718 = (t2520 * 0.4000000059604645_f32);
    t2719 = (t2521 * 0.4000000059604645_f32);
    t2720 = (t2540 * 0.3499999940395355_f32);
    t2721 = (t2541 * 0.3499999940395355_f32);
    t2722 = (t2542 * 0.3499999940395355_f32);
    t2723 = (origin[0] - t2720);
    t2724 = (t2523 - t2721);
    t2725 = (origin[2] - t2722);
    t2726 = (t2723 - t2717);
    t2727 = (t2724 - t2718);
    t2728 = (t2725 - t2719);
    t2729 = (t2726 - 0.0_f32);
    t2730 = (t2727 - 0.0_f32);
    t2731 = (t2728 - 0.0_f32);
    t2732 = (t2519 * 0.2800000011920929_f32);
    t2733 = (t2520 * 0.2800000011920929_f32);
    t2734 = (t2521 * 0.2800000011920929_f32);
    t2735 = (t2550 * 0.3799999952316284_f32);
    t2736 = (t2551 * 0.3799999952316284_f32);
    t2737 = (t2547 * 0.3799999952316284_f32);
    t2738 = (t2540 * 0.3499999940395355_f32);
    t2739 = (t2541 * 0.3499999940395355_f32);
    t2740 = (t2542 * 0.3499999940395355_f32);
    t2741 = (origin[0] - t2738);
    t2742 = (t2523 - t2739);
    t2743 = (origin[2] - t2740);
    t2744 = (t2735 + t2741);
    t2745 = (t2736 + t2742);
    t2746 = (t2737 + t2743);
    t2747 = (t2744 - t2732);
    t2748 = (t2745 - t2733);
    t2749 = (t2746 - t2734);
    t2750 = (t2747 - 0.0_f32);
    t2751 = (t2748 - 0.0_f32);
    t2752 = (t2749 - 0.0_f32);
    t2753 = (t2550 * 0.5_f32);
    t2754 = (t2551 * 0.5_f32);
    t2755 = (t2547 * 0.5_f32);
    t2756 = (t2540 * 0.3499999940395355_f32);
    t2757 = (t2541 * 0.3499999940395355_f32);
    t2758 = (t2542 * 0.3499999940395355_f32);
    t2759 = (origin[0] - t2756);
    t2760 = (t2523 - t2757);
    t2761 = (origin[2] - t2758);
    t2762 = (t2753 + t2759);
    t2763 = (t2754 + t2760);
    t2764 = (t2755 + t2761);
    t2765 = (t2762 - 0.0_f32);
    t2766 = (t2763 - 0.0_f32);
    t2767 = (t2764 - 0.0_f32);
    t2768 = (t2519 * 0.2800000011920929_f32);
    t2769 = (t2520 * 0.2800000011920929_f32);
    t2770 = (t2521 * 0.2800000011920929_f32);
    t2771 = (t2550 * 0.3799999952316284_f32);
    t2772 = (t2551 * 0.3799999952316284_f32);
    t2773 = (t2547 * 0.3799999952316284_f32);
    t2774 = (t2540 * 0.3499999940395355_f32);
    t2775 = (t2541 * 0.3499999940395355_f32);
    t2776 = (t2542 * 0.3499999940395355_f32);
    t2777 = (origin[0] - t2774);
    t2778 = (t2523 - t2775);
    t2779 = (origin[2] - t2776);
    t2780 = (t2771 + t2777);
    t2781 = (t2772 + t2778);
    t2782 = (t2773 + t2779);
    t2783 = (t2768 + t2780);
    t2784 = (t2769 + t2781);
    t2785 = (t2770 + t2782);
    t2786 = (t2783 - 0.0_f32);
    t2787 = (t2784 - 0.0_f32);
    t2788 = (t2785 - 0.0_f32);
    t2789 = (t2519 * 0.4000000059604645_f32);
    t2790 = (t2520 * 0.4000000059604645_f32);
    t2791 = (t2521 * 0.4000000059604645_f32);
    t2792 = (t2540 * 0.3499999940395355_f32);
    t2793 = (t2541 * 0.3499999940395355_f32);
    t2794 = (t2542 * 0.3499999940395355_f32);
    t2795 = (origin[0] - t2792);
    t2796 = (t2523 - t2793);
    t2797 = (origin[2] - t2794);
    t2798 = (t2789 + t2795);
    t2799 = (t2790 + t2796);
    t2800 = (t2791 + t2797);
    t2801 = (t2798 - 0.0_f32);
    t2802 = (t2799 - 0.0_f32);
    t2803 = (t2800 - 0.0_f32);
    t2804 = (t2559 * 0.0_f32);
    t2805 = (t2558 * 0.0_f32);
    t2806 = (t2805 + t2804);
    t2807 = (t2560 * 0.0_f32);
    t2808 = (t2806 + t2807);
    t2809 = !(t2808 > 9.999999747378752e-05_f32);
    if t2809 {
    } else {
    }
    t2834 = (t2574 * 0.0_f32);
    t2835 = (t2573 * 0.0_f32);
    t2836 = (t2835 + t2834);
    t2837 = (t2575 * 0.0_f32);
    t2838 = (t2836 + t2837);
    t2839 = !(t2838 > 9.999999747378752e-05_f32);
    if t2839 {
    } else {
    }
    t2864 = (t2589 * 0.0_f32);
    t2865 = (t2588 * 0.0_f32);
    t2866 = (t2865 + t2864);
    t2867 = (t2590 * 0.0_f32);
    t2868 = (t2866 + t2867);
    t2869 = !(t2868 > 9.999999747378752e-05_f32);
    if t2869 {
    } else {
    }
    t2894 = (t2604 * 0.0_f32);
    t2895 = (t2603 * 0.0_f32);
    t2896 = (t2895 + t2894);
    t2897 = (t2605 * 0.0_f32);
    t2898 = (t2896 + t2897);
    t2899 = !(t2898 > 9.999999747378752e-05_f32);
    if t2899 {
    } else {
    }
    t2924 = (t2619 * 0.0_f32);
    t2925 = (t2618 * 0.0_f32);
    t2926 = (t2925 + t2924);
    t2927 = (t2620 * 0.0_f32);
    t2928 = (t2926 + t2927);
    t2929 = !(t2928 > 9.999999747378752e-05_f32);
    if t2929 {
    } else {
    }
    t2954 = (t2628 * 0.0_f32);
    t2955 = (t2627 * 0.0_f32);
    t2956 = (t2955 + t2954);
    t2957 = (t2629 * 0.0_f32);
    t2958 = (t2956 + t2957);
    t2959 = !(t2958 > 9.999999747378752e-05_f32);
    if t2959 {
    } else {
    }
    t2984 = (t2643 * 0.0_f32);
    t2985 = (t2642 * 0.0_f32);
    t2986 = (t2985 + t2984);
    t2987 = (t2644 * 0.0_f32);
    t2988 = (t2986 + t2987);
    t2989 = !(t2988 > 9.999999747378752e-05_f32);
    if t2989 {
    } else {
    }
    t3014 = (t2664 * 0.0_f32);
    t3015 = (t2663 * 0.0_f32);
    t3016 = (t3015 + t3014);
    t3017 = (t2665 * 0.0_f32);
    t3018 = (t3016 + t3017);
    t3019 = !(t3018 > 9.999999747378752e-05_f32);
    if t3019 {
    } else {
    }
    t3044 = (t2679 * 0.0_f32);
    t3045 = (t2678 * 0.0_f32);
    t3046 = (t3045 + t3044);
    t3047 = (t2680 * 0.0_f32);
    t3048 = (t3046 + t3047);
    t3049 = !(t3048 > 9.999999747378752e-05_f32);
    if t3049 {
    } else {
    }
    t3074 = (t2700 * 0.0_f32);
    t3075 = (t2699 * 0.0_f32);
    t3076 = (t3075 + t3074);
    t3077 = (t2701 * 0.0_f32);
    t3078 = (t3076 + t3077);
    t3079 = !(t3078 > 9.999999747378752e-05_f32);
    if t3079 {
    } else {
    }
    t3104 = (t2715 * 0.0_f32);
    t3105 = (t2714 * 0.0_f32);
    t3106 = (t3105 + t3104);
    t3107 = (t2716 * 0.0_f32);
    t3108 = (t3106 + t3107);
    t3109 = !(t3108 > 9.999999747378752e-05_f32);
    if t3109 {
    } else {
    }
    t3134 = (t2730 * 0.0_f32);
    t3135 = (t2729 * 0.0_f32);
    t3136 = (t3135 + t3134);
    t3137 = (t2731 * 0.0_f32);
    t3138 = (t3136 + t3137);
    t3139 = !(t3138 > 9.999999747378752e-05_f32);
    if t3139 {
    } else {
    }
    t3164 = (t2751 * 0.0_f32);
    t3165 = (t2750 * 0.0_f32);
    t3166 = (t3165 + t3164);
    t3167 = (t2752 * 0.0_f32);
    t3168 = (t3166 + t3167);
    t3169 = !(t3168 > 9.999999747378752e-05_f32);
    if t3169 {
    } else {
    }
    t3194 = (t2766 * 0.0_f32);
    t3195 = (t2765 * 0.0_f32);
    t3196 = (t3195 + t3194);
    t3197 = (t2767 * 0.0_f32);
    t3198 = (t3196 + t3197);
    t3199 = !(t3198 > 9.999999747378752e-05_f32);
    if t3199 {
    } else {
    }
    t3224 = (t2787 * 0.0_f32);
    t3225 = (t2786 * 0.0_f32);
    t3226 = (t3225 + t3224);
    t3227 = (t2788 * 0.0_f32);
    t3228 = (t3226 + t3227);
    t3229 = !(t3228 > 9.999999747378752e-05_f32);
    if t3229 {
    } else {
    }
    t3254 = (t2802 * 0.0_f32);
    t3255 = (t2801 * 0.0_f32);
    t3256 = (t3255 + t3254);
    t3257 = (t2803 * 0.0_f32);
    t3258 = (t3256 + t3257);
    t3259 = !(t3258 > 9.999999747378752e-05_f32);
    if t3259 {
    } else {
    }
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 28,
        points: vec![
            [t2558, t2559, t2560],
            [t2642, t2643, t2644],
            [t2573, t2574, t2575],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 28,
        points: vec![
            [t2573, t2574, t2575],
            [t2642, t2643, t2644],
            [t2663, t2664, t2665],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 28,
        points: vec![
            [t2573, t2574, t2575],
            [t2663, t2664, t2665],
            [t2588, t2589, t2590],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 28,
        points: vec![
            [t2588, t2589, t2590],
            [t2663, t2664, t2665],
            [t2678, t2679, t2680],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 28,
        points: vec![
            [t2588, t2589, t2590],
            [t2678, t2679, t2680],
            [t2603, t2604, t2605],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 28,
        points: vec![
            [t2603, t2604, t2605],
            [t2678, t2679, t2680],
            [t2699, t2700, t2701],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 28,
        points: vec![
            [t2603, t2604, t2605],
            [t2699, t2700, t2701],
            [t2618, t2619, t2620],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 28,
        points: vec![
            [t2618, t2619, t2620],
            [t2699, t2700, t2701],
            [t2714, t2715, t2716],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 28,
        points: vec![
            [t2618, t2619, t2620],
            [t2714, t2715, t2716],
            [t2627, t2628, t2629],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 28,
        points: vec![
            [t2729, t2730, t2731],
            [t2558, t2559, t2560],
            [t2573, t2574, t2575],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 28,
        points: vec![
            [t2729, t2730, t2731],
            [t2573, t2574, t2575],
            [t2750, t2751, t2752],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 28,
        points: vec![
            [t2750, t2751, t2752],
            [t2573, t2574, t2575],
            [t2588, t2589, t2590],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 28,
        points: vec![
            [t2750, t2751, t2752],
            [t2588, t2589, t2590],
            [t2765, t2766, t2767],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 28,
        points: vec![
            [t2765, t2766, t2767],
            [t2588, t2589, t2590],
            [t2603, t2604, t2605],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 28,
        points: vec![
            [t2765, t2766, t2767],
            [t2603, t2604, t2605],
            [t2786, t2787, t2788],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 28,
        points: vec![
            [t2786, t2787, t2788],
            [t2603, t2604, t2605],
            [t2618, t2619, t2620],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 28,
        points: vec![
            [t2786, t2787, t2788],
            [t2618, t2619, t2620],
            [t2801, t2802, t2803],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 28,
        points: vec![
            [t2801, t2802, t2803],
            [t2618, t2619, t2620],
            [t2627, t2628, t2629],
        ],
    });
}

pub fn kind_11(
    kind: u8,
    terrain: &Terrain,
    origin: V3,
    axis: V3,
    water: f32,
    rng: &mut RandomState,
    out: &mut Vec<Primitive>,
) {
    let mut t3284: f32 = 0.0;
    let mut t3285: f32 = 0.0;
    let mut t3286: f32 = 0.0;
    let mut t3287: f32 = 0.0;
    let mut t3288: f32 = 0.0;
    let mut t3289: f32 = 0.0;
    let mut t3290: f32 = 0.0;
    let mut t3291: f32 = 0.0;
    let mut t3292: f32 = 0.0;
    let mut t3293: f32 = 0.0;
    let mut t3294: f32 = 0.0;
    let mut t3295: f32 = 0.0;
    let mut t3296: f32 = 0.0;
    let mut t3297: f32 = 0.0;
    let mut t3298: f32 = 0.0;
    let mut t3299: f32 = 0.0;
    let mut t3300: f32 = 0.0;
    let mut t3301: f32 = 0.0;
    let mut t3302: f32 = 0.0;
    let mut t3303: f32 = 0.0;
    let mut t3304: f32 = 0.0;
    let mut t3305: f32 = 0.0;
    let mut t3306: f32 = 0.0;
    let mut t3307: f32 = 0.0;
    let mut t3308: f32 = 0.0;
    let mut t3309: f32 = 0.0;
    let mut t3310: f32 = 0.0;
    let mut t3311: f32 = 0.0;
    let mut t3312: f32 = 0.0;
    let mut t3313: f32 = 0.0;
    let mut t3314: f32 = 0.0;
    let mut t3315: f32 = 0.0;
    let mut t3316: f32 = 0.0;
    let mut t3317: f32 = 0.0;
    let mut t3318: f32 = 0.0;
    let mut t3319: f32 = 0.0;
    let mut t3320: f32 = 0.0;
    let mut t3321: f32 = 0.0;
    let mut t3322: f32 = 0.0;
    let mut t3323: f32 = 0.0;
    let mut t3324: f32 = 0.0;
    let mut t3325: f32 = 0.0;
    let mut t3326: f32 = 0.0;
    let mut t3327: f32 = 0.0;
    let mut t3328: f32 = 0.0;
    let mut t3329: f32 = 0.0;
    let mut t3330: f32 = 0.0;
    let mut t3331: f32 = 0.0;
    let mut t3332: f32 = 0.0;
    let mut t3333: f32 = 0.0;
    let mut t3334: f32 = 0.0;
    let mut t3335: f32 = 0.0;
    let mut t3336: f32 = 0.0;
    let mut t3337: f32 = 0.0;
    let mut t3338: f32 = 0.0;
    let mut t3339: f32 = 0.0;
    let mut t3340: f32 = 0.0;
    let mut t3341: f32 = 0.0;
    let mut t3342: f32 = 0.0;
    let mut t3343: f32 = 0.0;
    let mut t3344: f32 = 0.0;
    let mut t3345: f32 = 0.0;
    let mut t3346: f32 = 0.0;
    let mut t3347: f32 = 0.0;
    let mut t3348: f32 = 0.0;
    let mut t3349: f32 = 0.0;
    let mut t3350: f32 = 0.0;
    let mut t3351: f32 = 0.0;
    let mut t3352: f32 = 0.0;
    let mut t3353: f32 = 0.0;
    let mut t3354: f32 = 0.0;
    let mut t3355: f32 = 0.0;
    let mut t3356: f32 = 0.0;
    let mut t3357: f32 = 0.0;
    let mut t3358: f32 = 0.0;
    let mut t3359: f32 = 0.0;
    let mut t3360: f32 = 0.0;
    let mut t3361: f32 = 0.0;
    let mut t3362: f32 = 0.0;
    let mut t3363: f32 = 0.0;
    let mut t3364: f32 = 0.0;
    let mut t3365: f32 = 0.0;
    let mut t3366: f32 = 0.0;
    let mut t3367: f32 = 0.0;
    let mut t3368: f32 = 0.0;
    let mut t3369: f32 = 0.0;
    let mut t3370: f32 = 0.0;
    let mut t3371: f32 = 0.0;
    let mut t3372: f32 = 0.0;
    let mut t3373: f32 = 0.0;
    let mut t3374: f32 = 0.0;
    let mut t3375: f32 = 0.0;
    let mut t3376: f32 = 0.0;
    let mut t3377: f32 = 0.0;
    let mut t3378: f32 = 0.0;
    let mut t3379: f32 = 0.0;
    let mut t3380: f32 = 0.0;
    let mut t3381: f32 = 0.0;
    let mut t3382: f32 = 0.0;
    let mut t3383: f32 = 0.0;
    let mut t3384: f32 = 0.0;
    let mut t3385: f32 = 0.0;
    let mut t3386: f32 = 0.0;
    let mut t3387: f32 = 0.0;
    let mut t3388: f32 = 0.0;
    let mut t3389: f32 = 0.0;
    let mut t3390: f32 = 0.0;
    let mut t3391: f32 = 0.0;
    let mut t3392: f32 = 0.0;
    let mut t3393: f32 = 0.0;
    let mut t3394: f32 = 0.0;
    let mut t3395: f32 = 0.0;
    let mut t3396: f32 = 0.0;
    let mut t3397: f32 = 0.0;
    let mut t3398: f32 = 0.0;
    let mut t3399: f32 = 0.0;
    let mut t3400: f32 = 0.0;
    let mut t3401: f32 = 0.0;
    let mut t3402: f32 = 0.0;
    let mut t3403: f32 = 0.0;
    let mut t3404: f32 = 0.0;
    let mut t3405: f32 = 0.0;
    let mut t3406: f32 = 0.0;
    let mut t3407: f32 = 0.0;
    let mut t3408: f32 = 0.0;
    let mut t3409: f32 = 0.0;
    let mut t3410: f32 = 0.0;
    let mut t3411: f32 = 0.0;
    let mut t3412: f32 = 0.0;
    let mut t3413: f32 = 0.0;
    let mut t3414: f32 = 0.0;
    let mut t3415: f32 = 0.0;
    let mut t3416: f32 = 0.0;
    let mut t3417: f32 = 0.0;
    let mut t3418: f32 = 0.0;
    let mut t3419: f32 = 0.0;
    let mut t3420: f32 = 0.0;
    let mut t3421: f32 = 0.0;
    let mut t3422: f32 = 0.0;
    let mut t3423: f32 = 0.0;
    let mut t3424: f32 = 0.0;
    let mut t3425: f32 = 0.0;
    let mut t3426: f32 = 0.0;
    let mut t3427: f32 = 0.0;
    let mut t3428: f32 = 0.0;
    let mut t3429: f32 = 0.0;
    let mut t3430: f32 = 0.0;
    let mut t3431: f32 = 0.0;
    let mut t3432: f32 = 0.0;
    let mut t3433: f32 = 0.0;
    let mut t3434: f32 = 0.0;
    let mut t3435: f32 = 0.0;
    let mut t3436: f32 = 0.0;
    let mut t3437: f32 = 0.0;
    let mut t3438: f32 = 0.0;
    let mut t3439: f32 = 0.0;
    let mut t3440: f32 = 0.0;
    let mut t3441: f32 = 0.0;
    let mut t3442: f32 = 0.0;
    let mut t3443: f32 = 0.0;
    let mut t3444: f32 = 0.0;
    let mut t3445: f32 = 0.0;
    let mut t3446: f32 = 0.0;
    let mut t3447: f32 = 0.0;
    let mut t3448: f32 = 0.0;
    let mut t3449: f32 = 0.0;
    let mut t3450: f32 = 0.0;
    let mut t3451: f32 = 0.0;
    let mut t3452: f32 = 0.0;
    let mut t3453: f32 = 0.0;
    let mut t3454: f32 = 0.0;
    let mut t3455: f32 = 0.0;
    t3284 = terrain.height(origin[0], origin[2]);
    t3285 = (axis[0] * 1.0_f32);
    t3286 = (axis[1] * 0.0_f32);
    t3287 = (0.0_f32 * axis[0]);
    t3288 = (0.0_f32 * axis[1]);
    t3289 = (t3286 - t3285);
    t3290 = (axis[2] * 1.0_f32);
    t3291 = (axis[2] * 0.0_f32);
    t3292 = (t3290 - t3288);
    t3293 = (t3287 - t3291);
    t3294 = (t3292 * t3292);
    t3295 = (t3293 * t3293);
    t3296 = (t3295 + t3294);
    t3297 = (t3289 * t3289);
    t3298 = (t3296 + t3297);
    t3299 = sqrt(t3298);
    t3300 = (t3299 + 0.0010000000474974513_f32);
    t3301 = (t3292 / t3300);
    t3302 = (t3293 / t3300);
    t3303 = (t3289 / t3300);
    t3304 = (t3302 * axis[0]);
    t3305 = (t3301 * axis[1]);
    t3306 = (t3301 * axis[2]);
    t3307 = (t3302 * axis[2]);
    t3308 = (t3304 - t3305);
    t3309 = (t3303 * axis[1]);
    t3310 = (t3303 * axis[0]);
    t3311 = (t3309 - t3307);
    t3312 = (t3306 - t3310);
    t3313 = (axis[0] * 0.5_f32);
    t3314 = (axis[1] * 0.5_f32);
    t3315 = (axis[2] * 0.5_f32);
    t3316 = (t3311 * 1.2000000476837158_f32);
    t3317 = (t3312 * 1.2000000476837158_f32);
    t3318 = (t3308 * 1.2000000476837158_f32);
    t3319 = (t3301 * 0.5_f32);
    t3320 = (t3302 * 0.5_f32);
    t3321 = (t3303 * 0.5_f32);
    t3322 = (axis[0] * 1.0_f32);
    t3323 = (axis[1] * 1.0_f32);
    t3324 = (axis[2] * 1.0_f32);
    t3325 = (t3311 * 2.200000047683716_f32);
    t3326 = (t3312 * 2.200000047683716_f32);
    t3327 = (t3308 * 2.200000047683716_f32);
    t3328 = (t3301 * 1.0_f32);
    t3329 = (t3302 * 1.0_f32);
    t3330 = (t3303 * 1.0_f32);
    t3331 = (t3328 + origin[0]);
    t3332 = (t3329 + t3284);
    t3333 = (t3330 + origin[2]);
    t3334 = (t3325 + t3331);
    t3335 = (t3326 + t3332);
    t3336 = (t3327 + t3333);
    t3337 = (t3334 - t3322);
    t3338 = (t3335 - t3323);
    t3339 = (t3336 - t3324);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 144,
        points: vec![
            [t3337, t3338, t3339],
            [t3319, t3320, t3321],
            [t3316, t3317, t3318],
            [t3313, t3314, t3315],
        ],
    });
    t3340 = (axis[0] * 0.5_f32);
    t3341 = (axis[1] * 0.5_f32);
    t3342 = (axis[2] * 0.5_f32);
    t3343 = (t3311 * 1.2000000476837158_f32);
    t3344 = (t3312 * 1.2000000476837158_f32);
    t3345 = (t3308 * 1.2000000476837158_f32);
    t3346 = (t3301 * 0.5_f32);
    t3347 = (t3302 * 0.5_f32);
    t3348 = (t3303 * 0.5_f32);
    t3349 = (axis[0] * 1.0_f32);
    t3350 = (axis[1] * 1.0_f32);
    t3351 = (axis[2] * 1.0_f32);
    t3352 = (t3311 * 2.200000047683716_f32);
    t3353 = (t3312 * 2.200000047683716_f32);
    t3354 = (t3308 * 2.200000047683716_f32);
    t3355 = (t3301 * 1.0_f32);
    t3356 = (t3302 * 1.0_f32);
    t3357 = (t3303 * 1.0_f32);
    t3358 = (origin[0] - t3355);
    t3359 = (t3284 - t3356);
    t3360 = (origin[2] - t3357);
    t3361 = (t3352 + t3358);
    t3362 = (t3353 + t3359);
    t3363 = (t3354 + t3360);
    t3364 = (t3361 - t3349);
    t3365 = (t3362 - t3350);
    t3366 = (t3363 - t3351);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 144,
        points: vec![
            [t3364, t3365, t3366],
            [t3346, t3347, t3348],
            [t3343, t3344, t3345],
            [t3340, t3341, t3342],
        ],
    });
    t3367 = (axis[0] * 0.5_f32);
    t3368 = (axis[1] * 0.5_f32);
    t3369 = (axis[2] * 0.5_f32);
    t3370 = (t3311 * 1.0_f32);
    t3371 = (t3312 * 1.0_f32);
    t3372 = (t3308 * 1.0_f32);
    t3373 = (t3301 * 0.5_f32);
    t3374 = (t3302 * 0.5_f32);
    t3375 = (t3303 * 0.5_f32);
    t3376 = (axis[0] * 1.0_f32);
    t3377 = (axis[1] * 1.0_f32);
    t3378 = (axis[2] * 1.0_f32);
    t3379 = (t3311 * 2.0_f32);
    t3380 = (t3312 * 2.0_f32);
    t3381 = (t3308 * 2.0_f32);
    t3382 = (t3379 + origin[0]);
    t3383 = (t3380 + t3284);
    t3384 = (t3381 + origin[2]);
    t3385 = (t3382 - t3376);
    t3386 = (t3383 - t3377);
    t3387 = (t3384 - t3378);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 168,
        points: vec![
            [t3385, t3386, t3387],
            [t3373, t3374, t3375],
            [t3370, t3371, t3372],
            [t3367, t3368, t3369],
        ],
    });
    t3388 = (axis[0] * 0.5_f32);
    t3389 = (axis[1] * 0.5_f32);
    t3390 = (axis[2] * 0.5_f32);
    t3391 = (t3311 * 0.20000000298023224_f32);
    t3392 = (t3312 * 0.20000000298023224_f32);
    t3393 = (t3308 * 0.20000000298023224_f32);
    t3394 = (t3301 * 0.5_f32);
    t3395 = (t3302 * 0.5_f32);
    t3396 = (t3303 * 0.5_f32);
    t3397 = (axis[0] * 1.0_f32);
    t3398 = (axis[1] * 1.0_f32);
    t3399 = (axis[2] * 1.0_f32);
    t3400 = (t3311 * 3.200000047683716_f32);
    t3401 = (t3312 * 3.200000047683716_f32);
    t3402 = (t3308 * 3.200000047683716_f32);
    t3403 = (t3400 + origin[0]);
    t3404 = (t3401 + t3284);
    t3405 = (t3402 + origin[2]);
    t3406 = (t3403 - t3397);
    t3407 = (t3404 - t3398);
    t3408 = (t3405 - t3399);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 144,
        points: vec![
            [t3406, t3407, t3408],
            [t3394, t3395, t3396],
            [t3391, t3392, t3393],
            [t3388, t3389, t3390],
        ],
    });
    t3409 = (axis[0] * 1.0_f32);
    t3410 = (axis[1] * 1.0_f32);
    t3411 = (axis[2] * 1.0_f32);
    t3412 = (t3311 * 1.2000000476837158_f32);
    t3413 = (t3312 * 1.2000000476837158_f32);
    t3414 = (t3308 * 1.2000000476837158_f32);
    t3415 = (t3301 * 1.5_f32);
    t3416 = (t3302 * 1.5_f32);
    t3417 = (t3303 * 1.5_f32);
    t3418 = (axis[0] * 0.5_f32);
    t3419 = (axis[1] * 0.5_f32);
    t3420 = (axis[2] * 0.5_f32);
    t3421 = (t3311 * 2.200000047683716_f32);
    t3422 = (t3312 * 2.200000047683716_f32);
    t3423 = (t3308 * 2.200000047683716_f32);
    t3424 = (t3421 + origin[0]);
    t3425 = (t3422 + t3284);
    t3426 = (t3423 + origin[2]);
    t3427 = (t3418 + t3424);
    t3428 = (t3419 + t3425);
    t3429 = (t3420 + t3426);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 184,
        points: vec![
            [t3427, t3428, t3429],
            [t3415, t3416, t3417],
            [t3412, t3413, t3414],
            [t3409, t3410, t3411],
        ],
    });
    t3430 = (axis[0] * 1.600000023841858_f32);
    t3431 = (axis[1] * 1.600000023841858_f32);
    t3432 = (axis[2] * 1.600000023841858_f32);
    t3433 = (t3311 * 0.10000000149011612_f32);
    t3434 = (t3312 * 0.10000000149011612_f32);
    t3435 = (t3308 * 0.10000000149011612_f32);
    t3436 = (t3301 * 1.600000023841858_f32);
    t3437 = (t3302 * 1.600000023841858_f32);
    t3438 = (t3303 * 1.600000023841858_f32);
    t3439 = (t3311 * 3.5_f32);
    t3440 = (t3312 * 3.5_f32);
    t3441 = (t3308 * 3.5_f32);
    t3442 = (t3439 + origin[0]);
    t3443 = (t3440 + t3284);
    t3444 = (t3441 + origin[2]);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 180,
        points: vec![
            [t3442, t3443, t3444],
            [t3436, t3437, t3438],
            [t3433, t3434, t3435],
            [t3430, t3431, t3432],
        ],
    });
    t3445 = (t3284 + 1.0_f32);
    t3446 = (t3445 * 0.5_f32);
    t3447 = (axis[0] * 1.5_f32);
    t3448 = (axis[1] * 1.5_f32);
    t3449 = (axis[2] * 1.5_f32);
    t3450 = (t3311 * t3446);
    t3451 = (t3312 * t3446);
    t3452 = (t3308 * t3446);
    t3453 = (t3301 * 1.5_f32);
    t3454 = (t3302 * 1.5_f32);
    t3455 = (t3303 * 1.5_f32);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 144,
        points: vec![
            [origin[0], t3446, origin[2]],
            [t3453, t3454, t3455],
            [t3450, t3451, t3452],
            [t3447, t3448, t3449],
        ],
    });
}

pub fn kind_12(
    kind: u8,
    terrain: &Terrain,
    origin: V3,
    axis: V3,
    water: f32,
    rng: &mut RandomState,
    out: &mut Vec<Primitive>,
) {
    let mut t3456: f32 = 0.0;
    let mut t3457: f32 = 0.0;
    let mut t3458: f32 = 0.0;
    let mut t3459: f32 = 0.0;
    let mut t3460: f32 = 0.0;
    let mut t3461: f32 = 0.0;
    let mut t3462: f32 = 0.0;
    let mut t3463: f32 = 0.0;
    let mut t3464: f32 = 0.0;
    let mut t3465: f32 = 0.0;
    let mut t3466: f32 = 0.0;
    let mut t3467: f32 = 0.0;
    let mut t3468: f32 = 0.0;
    let mut t3469: f32 = 0.0;
    let mut t3470: f32 = 0.0;
    let mut t3471: f32 = 0.0;
    let mut t3472: f32 = 0.0;
    let mut t3473: f32 = 0.0;
    let mut t3474: f32 = 0.0;
    let mut t3475: f32 = 0.0;
    let mut t3476: f32 = 0.0;
    let mut t3477: f32 = 0.0;
    let mut t3478: f32 = 0.0;
    let mut t3479: f32 = 0.0;
    let mut t3480: f32 = 0.0;
    let mut t3481: f32 = 0.0;
    let mut t3482: f32 = 0.0;
    let mut t3483: f32 = 0.0;
    let mut t3484: f32 = 0.0;
    let mut t3485: f32 = 0.0;
    let mut t3486: f32 = 0.0;
    let mut t3487: f32 = 0.0;
    let mut t3488: f32 = 0.0;
    let mut t3489: f32 = 0.0;
    let mut t3490: f32 = 0.0;
    let mut t3491: f32 = 0.0;
    let mut t3492: f32 = 0.0;
    let mut t3493: f32 = 0.0;
    let mut t3494: f32 = 0.0;
    let mut t3495: f32 = 0.0;
    let mut t3496: f32 = 0.0;
    let mut t3497: f32 = 0.0;
    let mut t3498: f32 = 0.0;
    let mut t3499: f32 = 0.0;
    let mut t3500: f32 = 0.0;
    let mut t3501: f32 = 0.0;
    let mut t3502: f32 = 0.0;
    let mut t3503: f32 = 0.0;
    let mut t3504: f32 = 0.0;
    let mut t3505: f32 = 0.0;
    let mut t3506: f32 = 0.0;
    let mut t3507: f32 = 0.0;
    let mut t3508: f32 = 0.0;
    let mut t3509: f32 = 0.0;
    let mut t3510: f32 = 0.0;
    let mut t3511: f32 = 0.0;
    let mut t3512: f32 = 0.0;
    let mut t3513: f32 = 0.0;
    let mut t3514: f32 = 0.0;
    let mut t3515: f32 = 0.0;
    let mut t3516: f32 = 0.0;
    let mut t3517: f32 = 0.0;
    let mut t3518: f32 = 0.0;
    let mut t3519: f32 = 0.0;
    let mut t3520: f32 = 0.0;
    let mut t3521: f32 = 0.0;
    let mut t3522: f32 = 0.0;
    let mut t3523: f32 = 0.0;
    let mut t3524: f32 = 0.0;
    let mut t3525: f32 = 0.0;
    let mut t3526: f32 = 0.0;
    let mut t3527: f32 = 0.0;
    let mut t3528: f32 = 0.0;
    let mut t3529: f32 = 0.0;
    let mut t3530: f32 = 0.0;
    let mut t3531: f32 = 0.0;
    let mut t3532: f32 = 0.0;
    let mut t3533: f32 = 0.0;
    let mut t3534: f32 = 0.0;
    let mut t3535: f32 = 0.0;
    let mut t3536: f32 = 0.0;
    let mut t3537: f32 = 0.0;
    let mut t3538: f32 = 0.0;
    let mut t3539: f32 = 0.0;
    let mut t3540: f32 = 0.0;
    let mut t3541: f32 = 0.0;
    let mut t3542: f32 = 0.0;
    let mut t3543: f32 = 0.0;
    let mut t3544: f32 = 0.0;
    let mut t3545: f32 = 0.0;
    let mut t3546: f32 = 0.0;
    let mut t3547: f32 = 0.0;
    let mut t3548: f32 = 0.0;
    let mut t3549: f32 = 0.0;
    let mut t3550: f32 = 0.0;
    let mut t3551: f32 = 0.0;
    let mut t3552: f32 = 0.0;
    let mut t3553: f32 = 0.0;
    let mut t3554: f32 = 0.0;
    let mut t3555: f32 = 0.0;
    let mut t3556: f32 = 0.0;
    let mut t3557: f32 = 0.0;
    let mut t3558: f32 = 0.0;
    let mut t3559: f32 = 0.0;
    let mut t3560: f32 = 0.0;
    let mut t3561: f32 = 0.0;
    let mut t3562: f32 = 0.0;
    let mut t3563: f32 = 0.0;
    let mut t3564: f32 = 0.0;
    let mut t3565: f32 = 0.0;
    let mut t3566: f32 = 0.0;
    let mut t3567: f32 = 0.0;
    let mut t3568: f32 = 0.0;
    let mut t3569: f32 = 0.0;
    let mut t3570: f32 = 0.0;
    let mut t3571: f32 = 0.0;
    let mut t3572: f32 = 0.0;
    let mut t3573: f32 = 0.0;
    let mut t3574: f32 = 0.0;
    let mut t3575: f32 = 0.0;
    let mut t3576: f32 = 0.0;
    let mut t3577: f32 = 0.0;
    let mut t3578: f32 = 0.0;
    let mut t3579: f32 = 0.0;
    let mut t3580: f32 = 0.0;
    let mut t3581: f32 = 0.0;
    let mut t3582: f32 = 0.0;
    let mut t3583: f32 = 0.0;
    let mut t3584: f32 = 0.0;
    let mut t3585: f32 = 0.0;
    let mut t3586: f32 = 0.0;
    let mut t3587: f32 = 0.0;
    let mut t3588: f32 = 0.0;
    let mut t3589: f32 = 0.0;
    let mut t3590: f32 = 0.0;
    let mut t3591: f32 = 0.0;
    let mut t3592: f32 = 0.0;
    let mut t3593: f32 = 0.0;
    let mut t3594: f32 = 0.0;
    let mut t3595: f32 = 0.0;
    let mut t3596: f32 = 0.0;
    let mut t3597: f32 = 0.0;
    let mut t3598: f32 = 0.0;
    let mut t3599: f32 = 0.0;
    let mut t3600: f32 = 0.0;
    let mut t3601: f32 = 0.0;
    let mut t3602: f32 = 0.0;
    let mut t3603: f32 = 0.0;
    let mut t3604: f32 = 0.0;
    let mut t3605: f32 = 0.0;
    let mut t3606: f32 = 0.0;
    let mut t3607: f32 = 0.0;
    let mut t3608: f32 = 0.0;
    let mut t3609: f32 = 0.0;
    let mut t3610: f32 = 0.0;
    let mut t3611: f32 = 0.0;
    let mut t3612: f32 = 0.0;
    let mut t3613: f32 = 0.0;
    let mut t3614: f32 = 0.0;
    let mut t3615: f32 = 0.0;
    let mut t3616: f32 = 0.0;
    let mut t3617: f32 = 0.0;
    let mut t3618: f32 = 0.0;
    let mut t3619: f32 = 0.0;
    let mut t3620: f32 = 0.0;
    let mut t3621: f32 = 0.0;
    let mut t3622: f32 = 0.0;
    let mut t3623: f32 = 0.0;
    let mut t3624: f32 = 0.0;
    let mut t3625: f32 = 0.0;
    let mut t3626: f32 = 0.0;
    let mut t3627: f32 = 0.0;
    let mut t3628: f32 = 0.0;
    let mut t3629: f32 = 0.0;
    let mut t3630: f32 = 0.0;
    let mut t3631: f32 = 0.0;
    let mut t3632: f32 = 0.0;
    let mut t3633: f32 = 0.0;
    let mut t3634: f32 = 0.0;
    let mut t3635: f32 = 0.0;
    let mut t3636: f32 = 0.0;
    let mut t3637: f32 = 0.0;
    let mut t3638: f32 = 0.0;
    let mut t3639: f32 = 0.0;
    let mut t3640: f32 = 0.0;
    let mut t3641: f32 = 0.0;
    let mut t3642: f32 = 0.0;
    let mut t3643: f32 = 0.0;
    let mut t3644: f32 = 0.0;
    let mut t3645: f32 = 0.0;
    let mut t3646: f32 = 0.0;
    let mut t3647: f32 = 0.0;
    let mut t3648: f32 = 0.0;
    let mut t3649: f32 = 0.0;
    let mut t3650: f32 = 0.0;
    let mut t3651: f32 = 0.0;
    let mut t3652: f32 = 0.0;
    let mut t3653: f32 = 0.0;
    let mut t3654: f32 = 0.0;
    let mut t3655: f32 = 0.0;
    let mut t3656: f32 = 0.0;
    let mut t3657: f32 = 0.0;
    let mut t3658: f32 = 0.0;
    let mut t3659: f32 = 0.0;
    let mut t3660: f32 = 0.0;
    let mut t3661: f32 = 0.0;
    let mut t3662: f32 = 0.0;
    let mut t3663: f32 = 0.0;
    let mut t3664: f32 = 0.0;
    let mut t3665: f32 = 0.0;
    let mut t3666: f32 = 0.0;
    let mut t3667: f32 = 0.0;
    let mut t3668: f32 = 0.0;
    let mut t3669: f32 = 0.0;
    let mut t3670: f32 = 0.0;
    let mut t3671: f32 = 0.0;
    let mut t3672: f32 = 0.0;
    let mut t3673: f32 = 0.0;
    let mut t3674: f32 = 0.0;
    let mut t3675: f32 = 0.0;
    let mut t3676: f32 = 0.0;
    let mut t3677: f32 = 0.0;
    let mut t3678: f32 = 0.0;
    let mut t3679: f32 = 0.0;
    let mut t3680: f32 = 0.0;
    let mut t3681: f32 = 0.0;
    let mut t3682: f32 = 0.0;
    let mut t3683: f32 = 0.0;
    let mut t3684: f32 = 0.0;
    let mut t3685: f32 = 0.0;
    let mut t3686: f32 = 0.0;
    let mut t3687: f32 = 0.0;
    let mut t3688: f32 = 0.0;
    let mut t3689: f32 = 0.0;
    let mut t3690: f32 = 0.0;
    let mut t3691: f32 = 0.0;
    let mut t3692: f32 = 0.0;
    let mut t3693: f32 = 0.0;
    let mut t3694: f32 = 0.0;
    let mut t3695: f32 = 0.0;
    let mut t3696: f32 = 0.0;
    let mut t3697: f32 = 0.0;
    let mut t3698: f32 = 0.0;
    let mut t3699: f32 = 0.0;
    let mut t3700: f32 = 0.0;
    let mut t3701: f32 = 0.0;
    let mut t3702: f32 = 0.0;
    let mut t3703: f32 = 0.0;
    let mut t3704: f32 = 0.0;
    let mut t3705: f32 = 0.0;
    let mut t3706: f32 = 0.0;
    let mut t3707: f32 = 0.0;
    let mut t3708: f32 = 0.0;
    let mut t3709: f32 = 0.0;
    let mut t3710: f32 = 0.0;
    let mut t3711: f32 = 0.0;
    let mut t3712: f32 = 0.0;
    let mut t3713: f32 = 0.0;
    let mut t3714: f32 = 0.0;
    let mut t3715: f32 = 0.0;
    let mut t3716: f32 = 0.0;
    let mut t3717: f32 = 0.0;
    let mut t3718: f32 = 0.0;
    let mut t3719: f32 = 0.0;
    let mut t3720: f32 = 0.0;
    let mut t3721: f32 = 0.0;
    let mut t3722: f32 = 0.0;
    let mut t3723: f32 = 0.0;
    let mut t3724: f32 = 0.0;
    let mut t3725: bool = false;
    let mut t3750: f32 = 0.0;
    let mut t3751: f32 = 0.0;
    let mut t3752: f32 = 0.0;
    let mut t3753: f32 = 0.0;
    let mut t3754: f32 = 0.0;
    let mut t3755: bool = false;
    let mut t3780: f32 = 0.0;
    let mut t3781: f32 = 0.0;
    let mut t3782: f32 = 0.0;
    let mut t3783: f32 = 0.0;
    let mut t3784: f32 = 0.0;
    let mut t3785: bool = false;
    let mut t3810: f32 = 0.0;
    let mut t3811: f32 = 0.0;
    let mut t3812: f32 = 0.0;
    let mut t3813: f32 = 0.0;
    let mut t3814: f32 = 0.0;
    let mut t3815: bool = false;
    let mut t3840: f32 = 0.0;
    let mut t3841: f32 = 0.0;
    let mut t3842: f32 = 0.0;
    let mut t3843: f32 = 0.0;
    let mut t3844: f32 = 0.0;
    let mut t3845: bool = false;
    let mut t3870: f32 = 0.0;
    let mut t3871: f32 = 0.0;
    let mut t3872: f32 = 0.0;
    let mut t3873: f32 = 0.0;
    let mut t3874: f32 = 0.0;
    let mut t3875: bool = false;
    let mut t3900: f32 = 0.0;
    let mut t3901: f32 = 0.0;
    let mut t3902: f32 = 0.0;
    let mut t3903: f32 = 0.0;
    let mut t3904: f32 = 0.0;
    let mut t3905: bool = false;
    let mut t3930: f32 = 0.0;
    let mut t3931: f32 = 0.0;
    let mut t3932: f32 = 0.0;
    let mut t3933: f32 = 0.0;
    let mut t3934: f32 = 0.0;
    let mut t3935: bool = false;
    let mut t3960: f32 = 0.0;
    let mut t3961: f32 = 0.0;
    let mut t3962: f32 = 0.0;
    let mut t3963: f32 = 0.0;
    let mut t3964: f32 = 0.0;
    let mut t3965: bool = false;
    let mut t3990: f32 = 0.0;
    let mut t3991: f32 = 0.0;
    let mut t3992: f32 = 0.0;
    let mut t3993: f32 = 0.0;
    let mut t3994: f32 = 0.0;
    let mut t3995: bool = false;
    let mut t4020: f32 = 0.0;
    let mut t4021: f32 = 0.0;
    let mut t4022: f32 = 0.0;
    let mut t4023: f32 = 0.0;
    let mut t4024: f32 = 0.0;
    let mut t4025: bool = false;
    let mut t4050: f32 = 0.0;
    let mut t4051: f32 = 0.0;
    let mut t4052: f32 = 0.0;
    let mut t4053: f32 = 0.0;
    let mut t4054: f32 = 0.0;
    let mut t4055: bool = false;
    let mut t4080: f32 = 0.0;
    let mut t4081: f32 = 0.0;
    let mut t4082: f32 = 0.0;
    let mut t4083: f32 = 0.0;
    let mut t4084: f32 = 0.0;
    let mut t4085: f32 = 0.0;
    let mut t4086: f32 = 0.0;
    let mut t4087: f32 = 0.0;
    let mut t4088: f32 = 0.0;
    let mut t4089: f32 = 0.0;
    let mut t4090: f32 = 0.0;
    let mut t4091: f32 = 0.0;
    let mut t4092: f32 = 0.0;
    let mut t4093: f32 = 0.0;
    let mut t4094: f32 = 0.0;
    let mut t4095: f32 = 0.0;
    let mut t4096: f32 = 0.0;
    let mut t4097: f32 = 0.0;
    let mut t4098: f32 = 0.0;
    let mut t4099: f32 = 0.0;
    let mut t4100: f32 = 0.0;
    let mut t4101: f32 = 0.0;
    let mut t4102: f32 = 0.0;
    let mut t4103: f32 = 0.0;
    let mut t4104: f32 = 0.0;
    let mut t4105: f32 = 0.0;
    let mut t4106: f32 = 0.0;
    let mut t4107: f32 = 0.0;
    let mut t4108: f32 = 0.0;
    let mut t4109: f32 = 0.0;
    let mut t4110: f32 = 0.0;
    let mut t4111: f32 = 0.0;
    let mut t4112: f32 = 0.0;
    let mut t4113: f32 = 0.0;
    let mut t4114: f32 = 0.0;
    let mut t4115: f32 = 0.0;
    let mut t4116: f32 = 0.0;
    let mut t4117: f32 = 0.0;
    let mut t4118: f32 = 0.0;
    let mut t4119: f32 = 0.0;
    let mut t4120: f32 = 0.0;
    let mut t4121: f32 = 0.0;
    let mut t4122: f32 = 0.0;
    let mut t4123: f32 = 0.0;
    let mut t4124: f32 = 0.0;
    let mut t4125: f32 = 0.0;
    let mut t4126: f32 = 0.0;
    let mut t4127: f32 = 0.0;
    let mut t4128: f32 = 0.0;
    let mut t4129: f32 = 0.0;
    let mut t4130: f32 = 0.0;
    let mut t4131: f32 = 0.0;
    let mut t4132: f32 = 0.0;
    let mut t4133: f32 = 0.0;
    let mut t4134: f32 = 0.0;
    let mut t4135: f32 = 0.0;
    let mut t4136: f32 = 0.0;
    let mut t4137: f32 = 0.0;
    let mut t4138: f32 = 0.0;
    let mut t4139: f32 = 0.0;
    let mut t4140: f32 = 0.0;
    let mut t4141: f32 = 0.0;
    let mut t4142: f32 = 0.0;
    let mut t4143: f32 = 0.0;
    let mut t4144: f32 = 0.0;
    let mut t4145: f32 = 0.0;
    let mut t4146: f32 = 0.0;
    let mut t4147: f32 = 0.0;
    let mut t4148: f32 = 0.0;
    let mut t4149: f32 = 0.0;
    let mut t4150: f32 = 0.0;
    let mut t4151: f32 = 0.0;
    let mut t4152: f32 = 0.0;
    let mut t4153: f32 = 0.0;
    let mut t4154: f32 = 0.0;
    let mut t4155: f32 = 0.0;
    let mut t4156: f32 = 0.0;
    let mut t4157: f32 = 0.0;
    let mut t4158: f32 = 0.0;
    let mut t4159: f32 = 0.0;
    let mut t4160: f32 = 0.0;
    let mut t4161: f32 = 0.0;
    let mut t4162: f32 = 0.0;
    let mut t4163: f32 = 0.0;
    let mut t4164: f32 = 0.0;
    let mut t4165: f32 = 0.0;
    let mut t4166: f32 = 0.0;
    let mut t4167: f32 = 0.0;
    let mut t4168: f32 = 0.0;
    let mut t4169: f32 = 0.0;
    let mut t4170: f32 = 0.0;
    let mut t4171: f32 = 0.0;
    let mut t4172: f32 = 0.0;
    let mut t4173: f32 = 0.0;
    let mut t4174: f32 = 0.0;
    let mut t4175: f32 = 0.0;
    let mut t4176: f32 = 0.0;
    let mut t4177: f32 = 0.0;
    let mut t4178: f32 = 0.0;
    let mut t4179: f32 = 0.0;
    let mut t4180: f32 = 0.0;
    let mut t4181: f32 = 0.0;
    let mut t4182: f32 = 0.0;
    let mut t4183: f32 = 0.0;
    let mut t4184: f32 = 0.0;
    let mut t4185: f32 = 0.0;
    let mut t4186: f32 = 0.0;
    let mut t4187: f32 = 0.0;
    let mut t4188: f32 = 0.0;
    let mut t4189: f32 = 0.0;
    let mut t4190: f32 = 0.0;
    let mut t4191: f32 = 0.0;
    let mut t4192: f32 = 0.0;
    let mut t4193: f32 = 0.0;
    let mut t4194: f32 = 0.0;
    let mut t4195: f32 = 0.0;
    let mut t4196: f32 = 0.0;
    let mut t4197: f32 = 0.0;
    let mut t4198: f32 = 0.0;
    let mut t4199: f32 = 0.0;
    let mut t4200: f32 = 0.0;
    let mut t4201: f32 = 0.0;
    let mut t4202: f32 = 0.0;
    let mut t4203: f32 = 0.0;
    let mut t4204: f32 = 0.0;
    let mut t4205: f32 = 0.0;
    let mut t4206: f32 = 0.0;
    let mut t4207: f32 = 0.0;
    let mut t4208: f32 = 0.0;
    let mut t4209: f32 = 0.0;
    let mut t4210: f32 = 0.0;
    let mut t4211: f32 = 0.0;
    let mut t4212: f32 = 0.0;
    let mut t4213: f32 = 0.0;
    let mut t4214: f32 = 0.0;
    let mut t4215: f32 = 0.0;
    let mut t4216: f32 = 0.0;
    let mut t4217: f32 = 0.0;
    let mut t4218: f32 = 0.0;
    let mut t4219: f32 = 0.0;
    let mut t4220: f32 = 0.0;
    let mut t4221: f32 = 0.0;
    let mut t4222: f32 = 0.0;
    let mut t4223: f32 = 0.0;
    let mut t4224: f32 = 0.0;
    let mut t4225: f32 = 0.0;
    let mut t4226: f32 = 0.0;
    let mut t4227: f32 = 0.0;
    let mut t4228: f32 = 0.0;
    let mut t4229: f32 = 0.0;
    let mut t4230: f32 = 0.0;
    let mut t4231: f32 = 0.0;
    let mut t4232: f32 = 0.0;
    let mut t4233: f32 = 0.0;
    let mut t4234: f32 = 0.0;
    let mut t4235: f32 = 0.0;
    let mut t4236: f32 = 0.0;
    let mut t4237: f32 = 0.0;
    let mut t4238: f32 = 0.0;
    let mut t4239: f32 = 0.0;
    let mut t4240: f32 = 0.0;
    let mut t4241: f32 = 0.0;
    let mut t4242: f32 = 0.0;
    let mut t4243: f32 = 0.0;
    let mut t4244: f32 = 0.0;
    let mut t4245: f32 = 0.0;
    let mut t4246: f32 = 0.0;
    let mut t4247: f32 = 0.0;
    let mut t4248: f32 = 0.0;
    let mut t4249: f32 = 0.0;
    let mut t4250: f32 = 0.0;
    let mut t4251: f32 = 0.0;
    let mut t4252: f32 = 0.0;
    let mut t4253: f32 = 0.0;
    let mut t4254: f32 = 0.0;
    let mut t4255: f32 = 0.0;
    let mut t4256: f32 = 0.0;
    let mut t4257: f32 = 0.0;
    let mut t4258: f32 = 0.0;
    let mut t4259: f32 = 0.0;
    let mut t4260: f32 = 0.0;
    let mut t4261: f32 = 0.0;
    let mut t4262: f32 = 0.0;
    let mut t4263: f32 = 0.0;
    let mut t4264: f32 = 0.0;
    let mut t4265: f32 = 0.0;
    let mut t4266: f32 = 0.0;
    let mut t4267: f32 = 0.0;
    let mut t4268: f32 = 0.0;
    let mut t4269: f32 = 0.0;
    let mut t4270: f32 = 0.0;
    let mut t4271: f32 = 0.0;
    let mut t4272: f32 = 0.0;
    let mut t4273: f32 = 0.0;
    let mut t4274: f32 = 0.0;
    let mut t4275: f32 = 0.0;
    let mut t4276: f32 = 0.0;
    let mut t4277: f32 = 0.0;
    let mut t4278: f32 = 0.0;
    let mut t4279: f32 = 0.0;
    let mut t4280: f32 = 0.0;
    let mut t4281: f32 = 0.0;
    let mut t4282: f32 = 0.0;
    let mut t4283: f32 = 0.0;
    let mut t4284: f32 = 0.0;
    let mut t4285: f32 = 0.0;
    let mut t4286: f32 = 0.0;
    let mut t4287: f32 = 0.0;
    let mut t4288: f32 = 0.0;
    let mut t4289: f32 = 0.0;
    let mut t4290: f32 = 0.0;
    let mut t4291: f32 = 0.0;
    let mut t4292: f32 = 0.0;
    let mut t4293: f32 = 0.0;
    let mut t4294: f32 = 0.0;
    let mut t4295: f32 = 0.0;
    let mut t4296: f32 = 0.0;
    let mut t4297: f32 = 0.0;
    let mut t4298: f32 = 0.0;
    let mut t4299: f32 = 0.0;
    let mut t4300: f32 = 0.0;
    let mut t4301: f32 = 0.0;
    let mut t4302: f32 = 0.0;
    let mut t4303: f32 = 0.0;
    let mut t4304: f32 = 0.0;
    let mut t4305: f32 = 0.0;
    let mut t4306: f32 = 0.0;
    let mut t4307: f32 = 0.0;
    let mut t4308: f32 = 0.0;
    let mut t4309: f32 = 0.0;
    let mut t4310: f32 = 0.0;
    let mut t4311: f32 = 0.0;
    let mut t4312: f32 = 0.0;
    let mut t4313: f32 = 0.0;
    let mut t4314: f32 = 0.0;
    let mut t4315: f32 = 0.0;
    let mut t4316: f32 = 0.0;
    let mut t4317: f32 = 0.0;
    let mut t4318: f32 = 0.0;
    let mut t4319: f32 = 0.0;
    let mut t4320: f32 = 0.0;
    let mut t4321: f32 = 0.0;
    let mut t4322: f32 = 0.0;
    let mut t4323: f32 = 0.0;
    let mut t4324: f32 = 0.0;
    let mut t4325: f32 = 0.0;
    let mut t4326: f32 = 0.0;
    let mut t4327: f32 = 0.0;
    let mut t4328: f32 = 0.0;
    let mut t4329: f32 = 0.0;
    let mut t4330: f32 = 0.0;
    let mut t4331: f32 = 0.0;
    let mut t4332: f32 = 0.0;
    let mut t4333: f32 = 0.0;
    let mut t4334: f32 = 0.0;
    let mut t4335: f32 = 0.0;
    let mut t4336: f32 = 0.0;
    let mut t4337: f32 = 0.0;
    let mut t4338: f32 = 0.0;
    let mut t4339: f32 = 0.0;
    let mut t4340: f32 = 0.0;
    let mut t4341: f32 = 0.0;
    let mut t4342: f32 = 0.0;
    let mut t4343: f32 = 0.0;
    let mut t4344: f32 = 0.0;
    let mut t4345: f32 = 0.0;
    let mut t4346: f32 = 0.0;
    let mut t4347: f32 = 0.0;
    let mut t4348: f32 = 0.0;
    let mut t4349: f32 = 0.0;
    let mut t4350: f32 = 0.0;
    let mut t4351: f32 = 0.0;
    let mut t4352: f32 = 0.0;
    let mut t4353: f32 = 0.0;
    let mut t4355: f32 = 0.0;
    let mut t4357: f32 = 0.0;
    let mut t4358: f32 = 0.0;
    let mut t4360: f32 = 0.0;
    let mut t4361: f32 = 0.0;
    let mut t4363: f32 = 0.0;
    let mut t4364: f32 = 0.0;
    let mut t4366: f32 = 0.0;
    let mut t4367: f32 = 0.0;
    let mut t4369: f32 = 0.0;
    let mut t4370: f32 = 0.0;
    let mut t4372: f32 = 0.0;
    let mut t4373: f32 = 0.0;
    let mut t4375: f32 = 0.0;
    let mut t4376: f32 = 0.0;
    let mut t4378: f32 = 0.0;
    let mut t4379: f32 = 0.0;
    let mut t4381: f32 = 0.0;
    let mut t4382: f32 = 0.0;
    let mut t4384: f32 = 0.0;
    let mut t4385: f32 = 0.0;
    let mut t4387: f32 = 0.0;
    let mut t4388: f32 = 0.0;
    let mut t4390: f32 = 0.0;
    let mut t4391: f32 = 0.0;
    let mut t4393: f32 = 0.0;
    let mut t4394: f32 = 0.0;
    let mut t4396: f32 = 0.0;
    let mut t4397: f32 = 0.0;
    let mut t4399: f32 = 0.0;
    let mut t4400: f32 = 0.0;
    let mut t4402: f32 = 0.0;
    let mut t4403: f32 = 0.0;
    let mut t4404: f32 = 0.0;
    let mut t4405: f32 = 0.0;
    let mut t4406: f32 = 0.0;
    let mut t4407: f32 = 0.0;
    let mut t4408: f32 = 0.0;
    let mut t4409: f32 = 0.0;
    let mut t4410: f32 = 0.0;
    let mut t4411: f32 = 0.0;
    let mut t4412: bool = false;
    let mut t4437: f32 = 0.0;
    let mut t4438: f32 = 0.0;
    let mut t4439: f32 = 0.0;
    let mut t4440: f32 = 0.0;
    let mut t4441: f32 = 0.0;
    let mut t4442: f32 = 0.0;
    let mut t4443: f32 = 0.0;
    let mut t4444: f32 = 0.0;
    let mut t4445: f32 = 0.0;
    let mut t4446: bool = false;
    let mut t4471: f32 = 0.0;
    let mut t4472: f32 = 0.0;
    let mut t4473: f32 = 0.0;
    let mut t4474: f32 = 0.0;
    let mut t4475: f32 = 0.0;
    let mut t4476: f32 = 0.0;
    let mut t4477: f32 = 0.0;
    let mut t4478: f32 = 0.0;
    let mut t4479: f32 = 0.0;
    let mut t4480: bool = false;
    let mut t4505: f32 = 0.0;
    let mut t4506: f32 = 0.0;
    let mut t4507: f32 = 0.0;
    let mut t4508: f32 = 0.0;
    let mut t4509: f32 = 0.0;
    let mut t4510: f32 = 0.0;
    let mut t4511: f32 = 0.0;
    let mut t4512: f32 = 0.0;
    let mut t4513: f32 = 0.0;
    let mut t4514: bool = false;
    t3456 = terrain.height(origin[0], origin[2]);
    t3457 = (t3456 + 0.5_f32);
    t3458 = (axis[0] * 1.0_f32);
    t3459 = (axis[1] * 0.0_f32);
    t3460 = (0.0_f32 * axis[0]);
    t3461 = (0.0_f32 * axis[1]);
    t3462 = (t3459 - t3458);
    t3463 = (axis[2] * 1.0_f32);
    t3464 = (axis[2] * 0.0_f32);
    t3465 = (t3463 - t3461);
    t3466 = (t3460 - t3464);
    t3467 = (t3465 * t3465);
    t3468 = (t3466 * t3466);
    t3469 = (t3468 + t3467);
    t3470 = (t3462 * t3462);
    t3471 = (t3469 + t3470);
    t3472 = sqrt(t3471);
    t3473 = (t3472 + 0.0010000000474974513_f32);
    t3474 = (t3465 / t3473);
    t3475 = (t3466 / t3473);
    t3476 = (t3462 / t3473);
    t3477 = (t3475 * axis[0]);
    t3478 = (t3474 * axis[1]);
    t3479 = (t3474 * axis[2]);
    t3480 = (t3475 * axis[2]);
    t3481 = (t3477 - t3478);
    t3482 = (t3476 * axis[1]);
    t3483 = (t3476 * axis[0]);
    t3484 = (t3482 - t3480);
    t3485 = (t3479 - t3483);
    t3486 = (t3484 * 3.0_f32);
    t3487 = (t3485 * 3.0_f32);
    t3488 = (t3481 * 3.0_f32);
    t3489 = (t3474 * 5.0_f32);
    t3490 = (t3475 * 5.0_f32);
    t3491 = (t3476 * 5.0_f32);
    t3492 = (axis[0] * 2.0_f32);
    t3493 = (axis[1] * 2.0_f32);
    t3494 = (axis[2] * 2.0_f32);
    t3495 = (t3492 + origin[0]);
    t3496 = (t3493 + t3457);
    t3497 = (t3494 + origin[2]);
    t3498 = (t3489 + t3495);
    t3499 = (t3490 + t3496);
    t3500 = (t3491 + t3497);
    t3501 = (t3486 + t3498);
    t3502 = (t3487 + t3499);
    t3503 = (t3488 + t3500);
    t3504 = (t3501 - 0.0_f32);
    t3505 = (t3502 - 0.0_f32);
    t3506 = (t3503 - 0.0_f32);
    t3507 = (t3484 * 3.0_f32);
    t3508 = (t3485 * 3.0_f32);
    t3509 = (t3481 * 3.0_f32);
    t3510 = (t3474 * 5.0_f32);
    t3511 = (t3475 * 5.0_f32);
    t3512 = (t3476 * 5.0_f32);
    t3513 = (axis[0] * 2.0_f32);
    t3514 = (axis[1] * 2.0_f32);
    t3515 = (axis[2] * 2.0_f32);
    t3516 = (t3513 + origin[0]);
    t3517 = (t3514 + t3457);
    t3518 = (t3515 + origin[2]);
    t3519 = (t3516 - t3510);
    t3520 = (t3517 - t3511);
    t3521 = (t3518 - t3512);
    t3522 = (t3507 + t3519);
    t3523 = (t3508 + t3520);
    t3524 = (t3509 + t3521);
    t3525 = (t3522 - 0.0_f32);
    t3526 = (t3523 - 0.0_f32);
    t3527 = (t3524 - 0.0_f32);
    t3528 = (t3484 * 3.0_f32);
    t3529 = (t3485 * 3.0_f32);
    t3530 = (t3481 * 3.0_f32);
    t3531 = (t3474 * 5.0_f32);
    t3532 = (t3475 * 5.0_f32);
    t3533 = (t3476 * 5.0_f32);
    t3534 = (axis[0] * 4.0_f32);
    t3535 = (axis[1] * 4.0_f32);
    t3536 = (axis[2] * 4.0_f32);
    t3537 = (origin[0] - t3534);
    t3538 = (t3457 - t3535);
    t3539 = (origin[2] - t3536);
    t3540 = (t3531 + t3537);
    t3541 = (t3532 + t3538);
    t3542 = (t3533 + t3539);
    t3543 = (t3528 + t3540);
    t3544 = (t3529 + t3541);
    t3545 = (t3530 + t3542);
    t3546 = (t3543 - 0.0_f32);
    t3547 = (t3544 - 0.0_f32);
    t3548 = (t3545 - 0.0_f32);
    t3549 = (t3484 * 3.0_f32);
    t3550 = (t3485 * 3.0_f32);
    t3551 = (t3481 * 3.0_f32);
    t3552 = (t3474 * 5.0_f32);
    t3553 = (t3475 * 5.0_f32);
    t3554 = (t3476 * 5.0_f32);
    t3555 = (axis[0] * 4.0_f32);
    t3556 = (axis[1] * 4.0_f32);
    t3557 = (axis[2] * 4.0_f32);
    t3558 = (origin[0] - t3555);
    t3559 = (t3457 - t3556);
    t3560 = (origin[2] - t3557);
    t3561 = (t3558 - t3552);
    t3562 = (t3559 - t3553);
    t3563 = (t3560 - t3554);
    t3564 = (t3549 + t3561);
    t3565 = (t3550 + t3562);
    t3566 = (t3551 + t3563);
    t3567 = (t3564 - 0.0_f32);
    t3568 = (t3565 - 0.0_f32);
    t3569 = (t3566 - 0.0_f32);
    t3570 = (t3484 * 5.0_f32);
    t3571 = (t3485 * 5.0_f32);
    t3572 = (t3481 * 5.0_f32);
    t3573 = (t3474 * 5.0_f32);
    t3574 = (t3475 * 5.0_f32);
    t3575 = (t3476 * 5.0_f32);
    t3576 = (axis[0] * 1.0_f32);
    t3577 = (axis[1] * 1.0_f32);
    t3578 = (axis[2] * 1.0_f32);
    t3579 = (origin[0] - t3576);
    t3580 = (t3457 - t3577);
    t3581 = (origin[2] - t3578);
    t3582 = (t3573 + t3579);
    t3583 = (t3574 + t3580);
    t3584 = (t3575 + t3581);
    t3585 = (t3570 + t3582);
    t3586 = (t3571 + t3583);
    t3587 = (t3572 + t3584);
    t3588 = (t3585 - 0.0_f32);
    t3589 = (t3586 - 0.0_f32);
    t3590 = (t3587 - 0.0_f32);
    t3591 = (t3484 * 5.0_f32);
    t3592 = (t3485 * 5.0_f32);
    t3593 = (t3481 * 5.0_f32);
    t3594 = (t3474 * 5.0_f32);
    t3595 = (t3475 * 5.0_f32);
    t3596 = (t3476 * 5.0_f32);
    t3597 = (axis[0] * 1.0_f32);
    t3598 = (axis[1] * 1.0_f32);
    t3599 = (axis[2] * 1.0_f32);
    t3600 = (origin[0] - t3597);
    t3601 = (t3457 - t3598);
    t3602 = (origin[2] - t3599);
    t3603 = (t3600 - t3594);
    t3604 = (t3601 - t3595);
    t3605 = (t3602 - t3596);
    t3606 = (t3591 + t3603);
    t3607 = (t3592 + t3604);
    t3608 = (t3593 + t3605);
    t3609 = (t3606 - 0.0_f32);
    t3610 = (t3607 - 0.0_f32);
    t3611 = (t3608 - 0.0_f32);
    t3612 = (t3484 * 3.0_f32);
    t3613 = (t3485 * 3.0_f32);
    t3614 = (t3481 * 3.0_f32);
    t3615 = (t3474 * 1.5_f32);
    t3616 = (t3475 * 1.5_f32);
    t3617 = (t3476 * 1.5_f32);
    t3618 = (axis[0] * 4.0_f32);
    t3619 = (axis[1] * 4.0_f32);
    t3620 = (axis[2] * 4.0_f32);
    t3621 = (t3618 + origin[0]);
    t3622 = (t3619 + t3457);
    t3623 = (t3620 + origin[2]);
    t3624 = (t3621 - t3615);
    t3625 = (t3622 - t3616);
    t3626 = (t3623 - t3617);
    t3627 = (t3612 + t3624);
    t3628 = (t3613 + t3625);
    t3629 = (t3614 + t3626);
    t3630 = (t3627 - 0.0_f32);
    t3631 = (t3628 - 0.0_f32);
    t3632 = (t3629 - 0.0_f32);
    t3633 = (t3484 * 3.0_f32);
    t3634 = (t3485 * 3.0_f32);
    t3635 = (t3481 * 3.0_f32);
    t3636 = (t3474 * 1.5_f32);
    t3637 = (t3475 * 1.5_f32);
    t3638 = (t3476 * 1.5_f32);
    t3639 = (axis[0] * 2.0_f32);
    t3640 = (axis[1] * 2.0_f32);
    t3641 = (axis[2] * 2.0_f32);
    t3642 = (t3639 + origin[0]);
    t3643 = (t3640 + t3457);
    t3644 = (t3641 + origin[2]);
    t3645 = (t3642 - t3636);
    t3646 = (t3643 - t3637);
    t3647 = (t3644 - t3638);
    t3648 = (t3633 + t3645);
    t3649 = (t3634 + t3646);
    t3650 = (t3635 + t3647);
    t3651 = (t3648 - 0.0_f32);
    t3652 = (t3649 - 0.0_f32);
    t3653 = (t3650 - 0.0_f32);
    t3654 = (t3484 * 3.0_f32);
    t3655 = (t3485 * 3.0_f32);
    t3656 = (t3481 * 3.0_f32);
    t3657 = (t3474 * 1.5_f32);
    t3658 = (t3475 * 1.5_f32);
    t3659 = (t3476 * 1.5_f32);
    t3660 = (axis[0] * 4.0_f32);
    t3661 = (axis[1] * 4.0_f32);
    t3662 = (axis[2] * 4.0_f32);
    t3663 = (t3660 + origin[0]);
    t3664 = (t3661 + t3457);
    t3665 = (t3662 + origin[2]);
    t3666 = (t3657 + t3663);
    t3667 = (t3658 + t3664);
    t3668 = (t3659 + t3665);
    t3669 = (t3654 + t3666);
    t3670 = (t3655 + t3667);
    t3671 = (t3656 + t3668);
    t3672 = (t3669 - 0.0_f32);
    t3673 = (t3670 - 0.0_f32);
    t3674 = (t3671 - 0.0_f32);
    t3675 = (t3484 * 3.0_f32);
    t3676 = (t3485 * 3.0_f32);
    t3677 = (t3481 * 3.0_f32);
    t3678 = (t3474 * 1.5_f32);
    t3679 = (t3475 * 1.5_f32);
    t3680 = (t3476 * 1.5_f32);
    t3681 = (axis[0] * 2.0_f32);
    t3682 = (axis[1] * 2.0_f32);
    t3683 = (axis[2] * 2.0_f32);
    t3684 = (t3681 + origin[0]);
    t3685 = (t3682 + t3457);
    t3686 = (t3683 + origin[2]);
    t3687 = (t3678 + t3684);
    t3688 = (t3679 + t3685);
    t3689 = (t3680 + t3686);
    t3690 = (t3675 + t3687);
    t3691 = (t3676 + t3688);
    t3692 = (t3677 + t3689);
    t3693 = (t3690 - 0.0_f32);
    t3694 = (t3691 - 0.0_f32);
    t3695 = (t3692 - 0.0_f32);
    t3696 = (t3484 * 4.0_f32);
    t3697 = (t3485 * 4.0_f32);
    t3698 = (t3481 * 4.0_f32);
    t3699 = (axis[0] * 4.0_f32);
    t3700 = (axis[1] * 4.0_f32);
    t3701 = (axis[2] * 4.0_f32);
    t3702 = (t3699 + origin[0]);
    t3703 = (t3700 + t3457);
    t3704 = (t3701 + origin[2]);
    t3705 = (t3696 + t3702);
    t3706 = (t3697 + t3703);
    t3707 = (t3698 + t3704);
    t3708 = (t3705 - 0.0_f32);
    t3709 = (t3706 - 0.0_f32);
    t3710 = (t3707 - 0.0_f32);
    t3711 = (t3484 * 4.0_f32);
    t3712 = (t3485 * 4.0_f32);
    t3713 = (t3481 * 4.0_f32);
    t3714 = (t3711 + origin[0]);
    t3715 = (t3712 + t3457);
    t3716 = (t3713 + origin[2]);
    t3717 = (t3714 - 0.0_f32);
    t3718 = (t3715 - 0.0_f32);
    t3719 = (t3716 - 0.0_f32);
    t3720 = (t3505 * 0.0_f32);
    t3721 = (t3504 * 0.0_f32);
    t3722 = (t3721 + t3720);
    t3723 = (t3506 * 0.0_f32);
    t3724 = (t3722 + t3723);
    t3725 = !(t3724 > 9.999999747378752e-05_f32);
    if t3725 {
    } else {
    }
    t3750 = (t3526 * 0.0_f32);
    t3751 = (t3525 * 0.0_f32);
    t3752 = (t3751 + t3750);
    t3753 = (t3527 * 0.0_f32);
    t3754 = (t3752 + t3753);
    t3755 = !(t3754 > 9.999999747378752e-05_f32);
    if t3755 {
    } else {
    }
    t3780 = (t3547 * 0.0_f32);
    t3781 = (t3546 * 0.0_f32);
    t3782 = (t3781 + t3780);
    t3783 = (t3548 * 0.0_f32);
    t3784 = (t3782 + t3783);
    t3785 = !(t3784 > 9.999999747378752e-05_f32);
    if t3785 {
    } else {
    }
    t3810 = (t3568 * 0.0_f32);
    t3811 = (t3567 * 0.0_f32);
    t3812 = (t3811 + t3810);
    t3813 = (t3569 * 0.0_f32);
    t3814 = (t3812 + t3813);
    t3815 = !(t3814 > 9.999999747378752e-05_f32);
    if t3815 {
    } else {
    }
    t3840 = (t3589 * 0.0_f32);
    t3841 = (t3588 * 0.0_f32);
    t3842 = (t3841 + t3840);
    t3843 = (t3590 * 0.0_f32);
    t3844 = (t3842 + t3843);
    t3845 = !(t3844 > 9.999999747378752e-05_f32);
    if t3845 {
    } else {
    }
    t3870 = (t3610 * 0.0_f32);
    t3871 = (t3609 * 0.0_f32);
    t3872 = (t3871 + t3870);
    t3873 = (t3611 * 0.0_f32);
    t3874 = (t3872 + t3873);
    t3875 = !(t3874 > 9.999999747378752e-05_f32);
    if t3875 {
    } else {
    }
    t3900 = (t3631 * 0.0_f32);
    t3901 = (t3630 * 0.0_f32);
    t3902 = (t3901 + t3900);
    t3903 = (t3632 * 0.0_f32);
    t3904 = (t3902 + t3903);
    t3905 = !(t3904 > 9.999999747378752e-05_f32);
    if t3905 {
    } else {
    }
    t3930 = (t3652 * 0.0_f32);
    t3931 = (t3651 * 0.0_f32);
    t3932 = (t3931 + t3930);
    t3933 = (t3653 * 0.0_f32);
    t3934 = (t3932 + t3933);
    t3935 = !(t3934 > 9.999999747378752e-05_f32);
    if t3935 {
    } else {
    }
    t3960 = (t3673 * 0.0_f32);
    t3961 = (t3672 * 0.0_f32);
    t3962 = (t3961 + t3960);
    t3963 = (t3674 * 0.0_f32);
    t3964 = (t3962 + t3963);
    t3965 = !(t3964 > 9.999999747378752e-05_f32);
    if t3965 {
    } else {
    }
    t3990 = (t3694 * 0.0_f32);
    t3991 = (t3693 * 0.0_f32);
    t3992 = (t3991 + t3990);
    t3993 = (t3695 * 0.0_f32);
    t3994 = (t3992 + t3993);
    t3995 = !(t3994 > 9.999999747378752e-05_f32);
    if t3995 {
    } else {
    }
    t4020 = (t3709 * 0.0_f32);
    t4021 = (t3708 * 0.0_f32);
    t4022 = (t4021 + t4020);
    t4023 = (t3710 * 0.0_f32);
    t4024 = (t4022 + t4023);
    t4025 = !(t4024 > 9.999999747378752e-05_f32);
    if t4025 {
    } else {
    }
    t4050 = (t3718 * 0.0_f32);
    t4051 = (t3717 * 0.0_f32);
    t4052 = (t4051 + t4050);
    t4053 = (t3719 * 0.0_f32);
    t4054 = (t4052 + t4053);
    t4055 = !(t4054 > 9.999999747378752e-05_f32);
    if t4055 {
    } else {
    }
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 168,
        points: vec![
            [t3504, t3505, t3506],
            [t3525, t3526, t3527],
            [t3588, t3589, t3590],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 168,
        points: vec![
            [t3588, t3589, t3590],
            [t3525, t3526, t3527],
            [t3609, t3610, t3611],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 168,
        points: vec![
            [t3588, t3589, t3590],
            [t3567, t3568, t3569],
            [t3546, t3547, t3548],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 168,
        points: vec![
            [t3588, t3589, t3590],
            [t3609, t3610, t3611],
            [t3567, t3568, t3569],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 188,
        points: vec![
            [t3546, t3547, t3548],
            [t3504, t3505, t3506],
            [t3588, t3589, t3590],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 188,
        points: vec![
            [t3525, t3526, t3527],
            [t3567, t3568, t3569],
            [t3609, t3610, t3611],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 168,
        points: vec![
            [t3630, t3631, t3632],
            [t3651, t3652, t3653],
            [t3708, t3709, t3710],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 168,
        points: vec![
            [t3708, t3709, t3710],
            [t3651, t3652, t3653],
            [t3717, t3718, t3719],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 168,
        points: vec![
            [t3708, t3709, t3710],
            [t3693, t3694, t3695],
            [t3672, t3673, t3674],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 168,
        points: vec![
            [t3708, t3709, t3710],
            [t3717, t3718, t3719],
            [t3693, t3694, t3695],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 188,
        points: vec![
            [t3672, t3673, t3674],
            [t3630, t3631, t3632],
            [t3708, t3709, t3710],
        ],
    });
    t4080 = (axis[0] * 3.0_f32);
    t4081 = (axis[1] * 3.0_f32);
    t4082 = (axis[2] * 3.0_f32);
    t4083 = (t3484 * 0.30000001192092896_f32);
    t4084 = (t3485 * 0.30000001192092896_f32);
    t4085 = (t3481 * 0.30000001192092896_f32);
    t4086 = (t3474 * 5.0_f32);
    t4087 = (t3475 * 5.0_f32);
    t4088 = (t3476 * 5.0_f32);
    t4089 = (t3484 * 2.700000047683716_f32);
    t4090 = (t3485 * 2.700000047683716_f32);
    t4091 = (t3481 * 2.700000047683716_f32);
    t4092 = (t4089 + origin[0]);
    t4093 = (t4090 + t3457);
    t4094 = (t4091 + origin[2]);
    t4095 = (t4092 - axis[0]);
    t4096 = (t4093 - axis[1]);
    t4097 = (t4094 - axis[2]);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 188,
        points: vec![
            [t4095, t4096, t4097],
            [t4086, t4087, t4088],
            [t4083, t4084, t4085],
            [t4080, t4081, t4082],
        ],
    });
    t4098 = (axis[0] * 0.6000000238418579_f32);
    t4099 = (axis[1] * 0.6000000238418579_f32);
    t4100 = (axis[2] * 0.6000000238418579_f32);
    t4101 = (t3484 * 0.6000000238418579_f32);
    t4102 = (t3485 * 0.6000000238418579_f32);
    t4103 = (t3481 * 0.6000000238418579_f32);
    t4104 = (t3474 * 5.010000228881836_f32);
    t4105 = (t3475 * 5.010000228881836_f32);
    t4106 = (t3476 * 5.010000228881836_f32);
    t4107 = (axis[0] * 0.5_f32);
    t4108 = (axis[1] * 0.5_f32);
    t4109 = (axis[2] * 0.5_f32);
    t4110 = (t3484 * 1.7999999523162842_f32);
    t4111 = (t3485 * 1.7999999523162842_f32);
    t4112 = (t3481 * 1.7999999523162842_f32);
    t4113 = (t4110 + origin[0]);
    t4114 = (t4111 + t3457);
    t4115 = (t4112 + origin[2]);
    t4116 = (t4107 + t4113);
    t4117 = (t4108 + t4114);
    t4118 = (t4109 + t4115);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 184,
        points: vec![
            [t4116, t4117, t4118],
            [t4104, t4105, t4106],
            [t4101, t4102, t4103],
            [t4098, t4099, t4100],
        ],
    });
    t4119 = (axis[0] * 0.6000000238418579_f32);
    t4120 = (axis[1] * 0.6000000238418579_f32);
    t4121 = (axis[2] * 0.6000000238418579_f32);
    t4122 = (t3484 * 0.6000000238418579_f32);
    t4123 = (t3485 * 0.6000000238418579_f32);
    t4124 = (t3481 * 0.6000000238418579_f32);
    t4125 = (t3474 * 5.010000228881836_f32);
    t4126 = (t3475 * 5.010000228881836_f32);
    t4127 = (t3476 * 5.010000228881836_f32);
    t4128 = (axis[0] * 2.5_f32);
    t4129 = (axis[1] * 2.5_f32);
    t4130 = (axis[2] * 2.5_f32);
    t4131 = (t3484 * 1.7999999523162842_f32);
    t4132 = (t3485 * 1.7999999523162842_f32);
    t4133 = (t3481 * 1.7999999523162842_f32);
    t4134 = (t4131 + origin[0]);
    t4135 = (t4132 + t3457);
    t4136 = (t4133 + origin[2]);
    t4137 = (t4134 - t4128);
    t4138 = (t4135 - t4129);
    t4139 = (t4136 - t4130);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 184,
        points: vec![
            [t4137, t4138, t4139],
            [t4125, t4126, t4127],
            [t4122, t4123, t4124],
            [t4119, t4120, t4121],
        ],
    });
    t4140 = (axis[0] * 3.009999990463257_f32);
    t4141 = (axis[1] * 3.009999990463257_f32);
    t4142 = (axis[2] * 3.009999990463257_f32);
    t4143 = (t3484 * 0.6000000238418579_f32);
    t4144 = (t3485 * 0.6000000238418579_f32);
    t4145 = (t3481 * 0.6000000238418579_f32);
    t4146 = (t3474 * 0.6000000238418579_f32);
    t4147 = (t3475 * 0.6000000238418579_f32);
    t4148 = (t3476 * 0.6000000238418579_f32);
    t4149 = (t3474 * 2.799999952316284_f32);
    t4150 = (t3475 * 2.799999952316284_f32);
    t4151 = (t3476 * 2.799999952316284_f32);
    t4152 = (t3484 * 1.7999999523162842_f32);
    t4153 = (t3485 * 1.7999999523162842_f32);
    t4154 = (t3481 * 1.7999999523162842_f32);
    t4155 = (t4152 + origin[0]);
    t4156 = (t4153 + t3457);
    t4157 = (t4154 + origin[2]);
    t4158 = (t4155 - axis[0]);
    t4159 = (t4156 - axis[1]);
    t4160 = (t4157 - axis[2]);
    t4161 = (t4149 + t4158);
    t4162 = (t4150 + t4159);
    t4163 = (t4151 + t4160);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 184,
        points: vec![
            [t4161, t4162, t4163],
            [t4146, t4147, t4148],
            [t4143, t4144, t4145],
            [t4140, t4141, t4142],
        ],
    });
    t4164 = (axis[0] * 3.009999990463257_f32);
    t4165 = (axis[1] * 3.009999990463257_f32);
    t4166 = (axis[2] * 3.009999990463257_f32);
    t4167 = (t3484 * 0.6000000238418579_f32);
    t4168 = (t3485 * 0.6000000238418579_f32);
    t4169 = (t3481 * 0.6000000238418579_f32);
    t4170 = (t3474 * 0.6000000238418579_f32);
    t4171 = (t3475 * 0.6000000238418579_f32);
    t4172 = (t3476 * 0.6000000238418579_f32);
    t4173 = (t3474 * 2.799999952316284_f32);
    t4174 = (t3475 * 2.799999952316284_f32);
    t4175 = (t3476 * 2.799999952316284_f32);
    t4176 = (t3484 * 1.7999999523162842_f32);
    t4177 = (t3485 * 1.7999999523162842_f32);
    t4178 = (t3481 * 1.7999999523162842_f32);
    t4179 = (t4176 + origin[0]);
    t4180 = (t4177 + t3457);
    t4181 = (t4178 + origin[2]);
    t4182 = (t4179 - axis[0]);
    t4183 = (t4180 - axis[1]);
    t4184 = (t4181 - axis[2]);
    t4185 = (t4182 - t4173);
    t4186 = (t4183 - t4174);
    t4187 = (t4184 - t4175);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 184,
        points: vec![
            [t4185, t4186, t4187],
            [t4170, t4171, t4172],
            [t4167, t4168, t4169],
            [t4164, t4165, t4166],
        ],
    });
    t4188 = (axis[0] * 2.0999999046325684_f32);
    t4189 = (axis[1] * 2.0999999046325684_f32);
    t4190 = (axis[2] * 2.0999999046325684_f32);
    t4191 = (t3484 * 1.100000023841858_f32);
    t4192 = (t3485 * 1.100000023841858_f32);
    t4193 = (t3481 * 1.100000023841858_f32);
    t4194 = (t3474 * 0.5_f32);
    t4195 = (t3475 * 0.5_f32);
    t4196 = (t3476 * 0.5_f32);
    t4197 = (t3484 * 1.100000023841858_f32);
    t4198 = (t3485 * 1.100000023841858_f32);
    t4199 = (t3481 * 1.100000023841858_f32);
    t4200 = (t4197 + origin[0]);
    t4201 = (t4198 + t3457);
    t4202 = (t4199 + origin[2]);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 168,
        points: vec![
            [t4200, t4201, t4202],
            [t4194, t4195, t4196],
            [t4191, t4192, t4193],
            [t4188, t4189, t4190],
        ],
    });
    t4203 = (axis[0] * 3.0_f32);
    t4204 = (axis[1] * 3.0_f32);
    t4205 = (axis[2] * 3.0_f32);
    t4206 = (t3484 * 1.2000000476837158_f32);
    t4207 = (t3485 * 1.2000000476837158_f32);
    t4208 = (t3481 * 1.2000000476837158_f32);
    t4209 = (t3474 * 5.0_f32);
    t4210 = (t3475 * 5.0_f32);
    t4211 = (t3476 * 5.0_f32);
    t4212 = (t3484 * 1.2000000476837158_f32);
    t4213 = (t3485 * 1.2000000476837158_f32);
    t4214 = (t3481 * 1.2000000476837158_f32);
    t4215 = (t4212 + origin[0]);
    t4216 = (t4213 + t3457);
    t4217 = (t4214 + origin[2]);
    t4218 = (t4215 - axis[0]);
    t4219 = (t4216 - axis[1]);
    t4220 = (t4217 - axis[2]);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 188,
        points: vec![
            [t4218, t4219, t4220],
            [t4209, t4210, t4211],
            [t4206, t4207, t4208],
            [t4203, t4204, t4205],
        ],
    });
    t4221 = (axis[0] * 0.20000000298023224_f32);
    t4222 = (axis[1] * 0.20000000298023224_f32);
    t4223 = (axis[2] * 0.20000000298023224_f32);
    t4224 = (t3484 * 1.9500000476837158_f32);
    t4225 = (t3485 * 1.9500000476837158_f32);
    t4226 = (t3481 * 1.9500000476837158_f32);
    t4227 = (t3474 * 0.20000000298023224_f32);
    t4228 = (t3475 * 0.20000000298023224_f32);
    t4229 = (t3476 * 0.20000000298023224_f32);
    t4230 = (axis[0] * 3.799999952316284_f32);
    t4231 = (axis[1] * 3.799999952316284_f32);
    t4232 = (axis[2] * 3.799999952316284_f32);
    t4233 = (t3484 * 1.0499999523162842_f32);
    t4234 = (t3485 * 1.0499999523162842_f32);
    t4235 = (t3481 * 1.0499999523162842_f32);
    t4236 = (t3474 * 1.2999999523162842_f32);
    t4237 = (t3475 * 1.2999999523162842_f32);
    t4238 = (t3476 * 1.2999999523162842_f32);
    t4239 = (t4236 + origin[0]);
    t4240 = (t4237 + t3457);
    t4241 = (t4238 + origin[2]);
    t4242 = (t4233 + t4239);
    t4243 = (t4234 + t4240);
    t4244 = (t4235 + t4241);
    t4245 = (t4230 + t4242);
    t4246 = (t4231 + t4243);
    t4247 = (t4232 + t4244);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 188,
        points: vec![
            [t4245, t4246, t4247],
            [t4227, t4228, t4229],
            [t4224, t4225, t4226],
            [t4221, t4222, t4223],
        ],
    });
    t4248 = (axis[0] * 0.20000000298023224_f32);
    t4249 = (axis[1] * 0.20000000298023224_f32);
    t4250 = (axis[2] * 0.20000000298023224_f32);
    t4251 = (t3484 * 1.9500000476837158_f32);
    t4252 = (t3485 * 1.9500000476837158_f32);
    t4253 = (t3481 * 1.9500000476837158_f32);
    t4254 = (t3474 * 0.20000000298023224_f32);
    t4255 = (t3475 * 0.20000000298023224_f32);
    t4256 = (t3476 * 0.20000000298023224_f32);
    t4257 = (axis[0] * 3.799999952316284_f32);
    t4258 = (axis[1] * 3.799999952316284_f32);
    t4259 = (axis[2] * 3.799999952316284_f32);
    t4260 = (t3484 * 1.0499999523162842_f32);
    t4261 = (t3485 * 1.0499999523162842_f32);
    t4262 = (t3481 * 1.0499999523162842_f32);
    t4263 = (t3474 * 1.2999999523162842_f32);
    t4264 = (t3475 * 1.2999999523162842_f32);
    t4265 = (t3476 * 1.2999999523162842_f32);
    t4266 = (origin[0] - t4263);
    t4267 = (t3457 - t4264);
    t4268 = (origin[2] - t4265);
    t4269 = (t4260 + t4266);
    t4270 = (t4261 + t4267);
    t4271 = (t4262 + t4268);
    t4272 = (t4257 + t4269);
    t4273 = (t4258 + t4270);
    t4274 = (t4259 + t4271);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 188,
        points: vec![
            [t4272, t4273, t4274],
            [t4254, t4255, t4256],
            [t4251, t4252, t4253],
            [t4248, t4249, t4250],
        ],
    });
    t4275 = (t3457 * 0.5_f32);
    t4276 = (axis[0] * 3.0_f32);
    t4277 = (axis[1] * 3.0_f32);
    t4278 = (axis[2] * 3.0_f32);
    t4279 = (t3484 * t4275);
    t4280 = (t3485 * t4275);
    t4281 = (t3481 * t4275);
    t4282 = (t3474 * 5.0_f32);
    t4283 = (t3475 * 5.0_f32);
    t4284 = (t3476 * 5.0_f32);
    t4285 = (axis[0] * 1.0_f32);
    t4286 = (axis[1] * 1.0_f32);
    t4287 = (axis[2] * 1.0_f32);
    t4288 = (origin[0] - t4285);
    t4289 = (t4275 - t4286);
    t4290 = (origin[2] - t4287);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 144,
        points: vec![
            [t4288, t4289, t4290],
            [t4282, t4283, t4284],
            [t4279, t4280, t4281],
            [t4276, t4277, t4278],
        ],
    });
    t4291 = (axis[0] * 0.25_f32);
    t4292 = (axis[1] * 0.25_f32);
    t4293 = (axis[2] * 0.25_f32);
    t4294 = (t3484 * t4275);
    t4295 = (t3485 * t4275);
    t4296 = (t3481 * t4275);
    t4297 = (t3474 * 1.5_f32);
    t4298 = (t3475 * 1.5_f32);
    t4299 = (t3476 * 1.5_f32);
    t4300 = (axis[0] * 2.25_f32);
    t4301 = (axis[1] * 2.25_f32);
    t4302 = (axis[2] * 2.25_f32);
    t4303 = (t4300 + origin[0]);
    t4304 = (t4301 + t4275);
    t4305 = (t4302 + origin[2]);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 144,
        points: vec![
            [t4303, t4304, t4305],
            [t4297, t4298, t4299],
            [t4294, t4295, t4296],
            [t4291, t4292, t4293],
        ],
    });
    t4306 = (t4275 - 0.15000000596046448_f32);
    t4307 = (axis[0] * 0.25_f32);
    t4308 = (axis[1] * 0.25_f32);
    t4309 = (axis[2] * 0.25_f32);
    t4310 = (t3484 * t4306);
    t4311 = (t3485 * t4306);
    t4312 = (t3481 * t4306);
    t4313 = (t3474 * 1.5_f32);
    t4314 = (t3475 * 1.5_f32);
    t4315 = (t3476 * 1.5_f32);
    t4316 = (axis[0] * 2.75_f32);
    t4317 = (axis[1] * 2.75_f32);
    t4318 = (axis[2] * 2.75_f32);
    t4319 = (t4316 + origin[0]);
    t4320 = (t4317 + t4306);
    t4321 = (t4318 + origin[2]);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 144,
        points: vec![
            [t4319, t4320, t4321],
            [t4313, t4314, t4315],
            [t4310, t4311, t4312],
            [t4307, t4308, t4309],
        ],
    });
    t4322 = (t4306 - 0.15000000596046448_f32);
    t4323 = (axis[0] * 0.25_f32);
    t4324 = (axis[1] * 0.25_f32);
    t4325 = (axis[2] * 0.25_f32);
    t4326 = (t3484 * t4322);
    t4327 = (t3485 * t4322);
    t4328 = (t3481 * t4322);
    t4329 = (t3474 * 1.5_f32);
    t4330 = (t3475 * 1.5_f32);
    t4331 = (t3476 * 1.5_f32);
    t4332 = (axis[0] * 3.25_f32);
    t4333 = (axis[1] * 3.25_f32);
    t4334 = (axis[2] * 3.25_f32);
    t4335 = (t4332 + origin[0]);
    t4336 = (t4333 + t4322);
    t4337 = (t4334 + origin[2]);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 144,
        points: vec![
            [t4335, t4336, t4337],
            [t4329, t4330, t4331],
            [t4326, t4327, t4328],
            [t4323, t4324, t4325],
        ],
    });
    t4338 = (t4322 - 0.15000000596046448_f32);
    t4339 = (axis[0] * 0.25_f32);
    t4340 = (axis[1] * 0.25_f32);
    t4341 = (axis[2] * 0.25_f32);
    t4342 = (t3484 * t4338);
    t4343 = (t3485 * t4338);
    t4344 = (t3481 * t4338);
    t4345 = (t3474 * 1.5_f32);
    t4346 = (t3475 * 1.5_f32);
    t4347 = (t3476 * 1.5_f32);
    t4348 = (axis[0] * 3.75_f32);
    t4349 = (axis[1] * 3.75_f32);
    t4350 = (axis[2] * 3.75_f32);
    t4351 = (t4348 + origin[0]);
    t4352 = (t4349 + t4338);
    t4353 = (t4350 + origin[2]);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 144,
        points: vec![
            [t4351, t4352, t4353],
            [t4345, t4346, t4347],
            [t4342, t4343, t4344],
            [t4339, t4340, t4341],
        ],
    });
    t4355 = (axis[0] * 2.0_f32);
    t4357 = (axis[2] * 2.0_f32);
    t4358 = (t3474 * 1.5_f32);
    t4360 = (t3476 * 1.5_f32);
    t4361 = (t4358 + origin[0]);
    t4363 = (t4360 + origin[2]);
    t4364 = (t4355 + t4361);
    t4366 = (t4357 + t4363);
    t4367 = (axis[0] * 2.0_f32);
    t4369 = (axis[2] * 2.0_f32);
    t4370 = (t3474 * 1.5_f32);
    t4372 = (t3476 * 1.5_f32);
    t4373 = (origin[0] - t4370);
    t4375 = (origin[2] - t4372);
    t4376 = (t4367 + t4373);
    t4378 = (t4369 + t4375);
    t4379 = (axis[0] * 4.0_f32);
    t4381 = (axis[2] * 4.0_f32);
    t4382 = (t3474 * 1.5_f32);
    t4384 = (t3476 * 1.5_f32);
    t4385 = (t4382 + origin[0]);
    t4387 = (t4384 + origin[2]);
    t4388 = (t4379 + t4385);
    t4390 = (t4381 + t4387);
    t4391 = (axis[0] * 4.0_f32);
    t4393 = (axis[2] * 4.0_f32);
    t4394 = (t3474 * 1.5_f32);
    t4396 = (t3476 * 1.5_f32);
    t4397 = (origin[0] - t4394);
    t4399 = (origin[2] - t4396);
    t4400 = (t4391 + t4397);
    t4402 = (t4393 + t4399);
    t4403 = terrain.height(t4364, t4366);
    t4404 = (t4364 - 0.0_f32);
    t4405 = (t4403 - 0.0_f32);
    t4406 = (t4366 - 0.0_f32);
    t4407 = (t4405 * 0.0_f32);
    t4408 = (t4404 * 0.0_f32);
    t4409 = (t4407 + t4408);
    t4410 = (t4406 * 0.0_f32);
    t4411 = (t4409 + t4410);
    t4412 = !(t4411 > 9.999999747378752e-05_f32);
    if t4412 {
    } else {
    }
    t4437 = terrain.height(t4376, t4378);
    t4438 = (t4376 - 0.0_f32);
    t4439 = (t4437 - 0.0_f32);
    t4440 = (t4378 - 0.0_f32);
    t4441 = (t4439 * 0.0_f32);
    t4442 = (t4438 * 0.0_f32);
    t4443 = (t4441 + t4442);
    t4444 = (t4440 * 0.0_f32);
    t4445 = (t4443 + t4444);
    t4446 = !(t4445 > 9.999999747378752e-05_f32);
    if t4446 {
    } else {
    }
    t4471 = terrain.height(t4388, t4390);
    t4472 = (t4388 - 0.0_f32);
    t4473 = (t4471 - 0.0_f32);
    t4474 = (t4390 - 0.0_f32);
    t4475 = (t4473 * 0.0_f32);
    t4476 = (t4472 * 0.0_f32);
    t4477 = (t4475 + t4476);
    t4478 = (t4474 * 0.0_f32);
    t4479 = (t4477 + t4478);
    t4480 = !(t4479 > 9.999999747378752e-05_f32);
    if t4480 {
    } else {
    }
    t4505 = terrain.height(t4400, t4402);
    t4506 = (t4400 - 0.0_f32);
    t4507 = (t4505 - 0.0_f32);
    t4508 = (t4402 - 0.0_f32);
    t4509 = (t4507 * 0.0_f32);
    t4510 = (t4506 * 0.0_f32);
    t4511 = (t4509 + t4510);
    t4512 = (t4508 * 0.0_f32);
    t4513 = (t4511 + t4512);
    t4514 = !(t4513 > 9.999999747378752e-05_f32);
    if t4514 {
    } else {
    }
}

pub fn kind_13(
    kind: u8,
    terrain: &Terrain,
    origin: V3,
    axis: V3,
    water: f32,
    rng: &mut RandomState,
    out: &mut Vec<Primitive>,
) {
    let mut t4539: f32 = 0.0;
    let mut t4540: f32 = 0.0;
    let mut t4541: f32 = 0.0;
    let mut t4542: f32 = 0.0;
    let mut t4543: f32 = 0.0;
    let mut t4544: f32 = 0.0;
    let mut t4545: f32 = 0.0;
    let mut t4546: f32 = 0.0;
    let mut t4547: f32 = 0.0;
    let mut t4548: f32 = 0.0;
    let mut t4549: f32 = 0.0;
    let mut t4550: f32 = 0.0;
    let mut t4551: f32 = 0.0;
    let mut t4552: f32 = 0.0;
    let mut t4553: f32 = 0.0;
    let mut t4554: f32 = 0.0;
    let mut t4555: f32 = 0.0;
    let mut t4556: f32 = 0.0;
    let mut t4557: f32 = 0.0;
    let mut t4558: f32 = 0.0;
    let mut t4559: f32 = 0.0;
    let mut t4560: f32 = 0.0;
    let mut t4561: f32 = 0.0;
    let mut t4562: f32 = 0.0;
    let mut t4563: f32 = 0.0;
    let mut t4564: f32 = 0.0;
    let mut t4565: f32 = 0.0;
    let mut t4566: f32 = 0.0;
    let mut t4567: f32 = 0.0;
    let mut t4568: f32 = 0.0;
    let mut t4569: f32 = 0.0;
    let mut t4570: f32 = 0.0;
    let mut t4571: f32 = 0.0;
    let mut t4572: f32 = 0.0;
    let mut t4573: f32 = 0.0;
    let mut t4574: f32 = 0.0;
    let mut t4575: f32 = 0.0;
    let mut t4576: f32 = 0.0;
    let mut t4577: f32 = 0.0;
    let mut t4578: f32 = 0.0;
    let mut t4579: f32 = 0.0;
    let mut t4602: f32 = 0.0;
    let mut t4603: f32 = 0.0;
    let mut t4604: f32 = 0.0;
    let mut t4605: f32 = 0.0;
    let mut t4606: f32 = 0.0;
    let mut t4607: f32 = 0.0;
    let mut t4608: f32 = 0.0;
    let mut t4609: f32 = 0.0;
    let mut t4610: f32 = 0.0;
    let mut t4611: f32 = 0.0;
    let mut t4580: f32 = 0.0;
    let mut t4581: f32 = 0.0;
    let mut t4582: f32 = 0.0;
    let mut t4583: f32 = 0.0;
    let mut t4584: f32 = 0.0;
    let mut t4585: f32 = 0.0;
    let mut t4586: f32 = 0.0;
    let mut t4587: f32 = 0.0;
    let mut t4588: f32 = 0.0;
    let mut t4589: f32 = 0.0;
    let mut t4590: f32 = 0.0;
    let mut t4591: f32 = 0.0;
    let mut t4592: f32 = 0.0;
    let mut t4593: f32 = 0.0;
    let mut t4594: f32 = 0.0;
    let mut t4595: f32 = 0.0;
    let mut t4596: f32 = 0.0;
    let mut t4597: f32 = 0.0;
    let mut t4598: f32 = 0.0;
    let mut t4599: f32 = 0.0;
    let mut t4600: f32 = 0.0;
    t4539 = terrain.height(origin[0], origin[2]);
    t4540 = (axis[0] * 1.0_f32);
    t4541 = (axis[1] * 0.0_f32);
    t4542 = (0.0_f32 * axis[0]);
    t4543 = (0.0_f32 * axis[1]);
    t4544 = (t4541 - t4540);
    t4545 = (axis[2] * 1.0_f32);
    t4546 = (axis[2] * 0.0_f32);
    t4547 = (t4545 - t4543);
    t4548 = (t4542 - t4546);
    t4549 = (t4547 * t4547);
    t4550 = (t4548 * t4548);
    t4551 = (t4550 + t4549);
    t4552 = (t4544 * t4544);
    t4553 = (t4551 + t4552);
    t4554 = sqrt(t4553);
    t4555 = (t4554 + 0.0010000000474974513_f32);
    t4556 = (t4547 / t4555);
    t4557 = (t4548 / t4555);
    t4558 = (t4544 / t4555);
    t4559 = (t4557 * axis[0]);
    t4560 = (t4556 * axis[1]);
    t4561 = (t4556 * axis[2]);
    t4562 = (t4557 * axis[2]);
    t4563 = (t4559 - t4560);
    t4564 = (t4558 * axis[1]);
    t4565 = (t4558 * axis[0]);
    t4566 = (t4564 - t4562);
    t4567 = (t4561 - t4565);
    t4568 = (t4539 * 0.5_f32);
    t4569 = (axis[0] * 6.0_f32);
    t4570 = (axis[1] * 6.0_f32);
    t4571 = (axis[2] * 6.0_f32);
    t4572 = (t4566 * t4568);
    t4573 = (t4567 * t4568);
    t4574 = (t4563 * t4568);
    t4575 = (t4556 * 6.0_f32);
    t4576 = (t4557 * 6.0_f32);
    t4577 = (t4558 * 6.0_f32);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 144,
        points: vec![
            [origin[0], t4568, origin[2]],
            [t4575, t4576, t4577],
            [t4572, t4573, t4574],
            [t4569, t4570, t4571],
        ],
    });
    t4578 = (t4539 + 20.0_f32);
    t4579 = t4539;
    while (t4578 > t4579) {
        t4580 = (axis[0] * 6.0_f32);
        t4581 = (axis[1] * 6.0_f32);
        t4582 = (axis[2] * 6.0_f32);
        t4583 = (t4566 * 0.6000000238418579_f32);
        t4584 = (t4567 * 0.6000000238418579_f32);
        t4585 = (t4563 * 0.6000000238418579_f32);
        t4586 = (t4556 * 6.0_f32);
        t4587 = (t4557 * 6.0_f32);
        t4588 = (t4558 * 6.0_f32);
        t4589 = (t4579 + 0.6000000238418579_f32);
        out.push(Primitive {
            kind,
            shape: "box".into(),
            color: 144,
            points: vec![
                [origin[0], t4589, origin[2]],
                [t4586, t4587, t4588],
                [t4583, t4584, t4585],
                [t4580, t4581, t4582],
            ],
        });
        t4590 = (axis[0] * 6.0_f32);
        t4591 = (axis[1] * 6.0_f32);
        t4592 = (axis[2] * 6.0_f32);
        t4593 = (t4566 * 0.699999988079071_f32);
        t4594 = (t4567 * 0.699999988079071_f32);
        t4595 = (t4563 * 0.699999988079071_f32);
        t4596 = (t4556 * 6.0_f32);
        t4597 = (t4557 * 6.0_f32);
        t4598 = (t4558 * 6.0_f32);
        t4599 = (t4579 + 1.899999976158142_f32);
        out.push(Primitive {
            kind,
            shape: "box".into(),
            color: 184,
            points: vec![
                [origin[0], t4599, origin[2]],
                [t4596, t4597, t4598],
                [t4593, t4594, t4595],
                [t4590, t4591, t4592],
            ],
        });
        t4600 = (t4579 + 2.5999999046325684_f32);
        t4579 = t4600;
    }
    t4602 = (axis[0] * 6.0_f32);
    t4603 = (axis[1] * 6.0_f32);
    t4604 = (axis[2] * 6.0_f32);
    t4605 = (t4566 * 0.6000000238418579_f32);
    t4606 = (t4567 * 0.6000000238418579_f32);
    t4607 = (t4563 * 0.6000000238418579_f32);
    t4608 = (t4556 * 6.0_f32);
    t4609 = (t4557 * 6.0_f32);
    t4610 = (t4558 * 6.0_f32);
    t4611 = (t4579 + 0.6000000238418579_f32);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 144,
        points: vec![
            [origin[0], t4611, origin[2]],
            [t4608, t4609, t4610],
            [t4605, t4606, t4607],
            [t4602, t4603, t4604],
        ],
    });
}

#[rustfmt::skip]
pub fn kind_14(kind:u8,terrain:&Terrain,origin:V3,axis:V3,water:f32,rng:&mut RandomState,out:&mut Vec<Primitive>) {
let mut t4612:f32=0.0;
let mut t4613:f32=0.0;
let mut t4614:f32=0.0;
let mut t4615:f32=0.0;
let mut t4616:f32=0.0;
let mut t4617:f32=0.0;
let mut t4618:f32=0.0;
let mut t4619:f32=0.0;
let mut t4620:f32=0.0;
let mut t4621:f32=0.0;
let mut t4622:f32=0.0;
let mut t4623:f32=0.0;
let mut t4624:f32=0.0;
let mut t4625:f32=0.0;
let mut t4626:f32=0.0;
let mut t4627:f32=0.0;
let mut t4628:f32=0.0;
let mut t4629:f32=0.0;
let mut t4630:f32=0.0;
let mut t4631:f32=0.0;
let mut t4632:f32=0.0;
let mut t4633:f32=0.0;
let mut t4634:f32=0.0;
let mut t4635:f32=0.0;
let mut t4636:f32=0.0;
let mut t4637:f32=0.0;
let mut t4638:f32=0.0;
let mut t4639:f32=0.0;
let mut t4640:f32=0.0;
let mut t4641:f32=0.0;
let mut t4643:f32=0.0;
let mut t4644:f32=0.0;
let mut t4646:f32=0.0;
let mut t4647:f32=0.0;
let mut t4649:f32=0.0;
let mut t4650:f32=0.0;
let mut t4652:f32=0.0;
let mut t4653:f32=0.0;
let mut t4655:f32=0.0;
let mut t4656:f32=0.0;
let mut t4658:f32=0.0;
let mut t4659:f32=0.0;
let mut t4661:f32=0.0;
let mut t4662:f32=0.0;
let mut t4664:f32=0.0;
let mut t4665:f32=0.0;
let mut t4667:f32=0.0;
let mut t4668:f32=0.0;
let mut t4670:f32=0.0;
let mut t4671:f32=0.0;
let mut t4673:f32=0.0;
let mut t4674:f32=0.0;
let mut t4676:f32=0.0;
let mut t4677:f32=0.0;
let mut t4678:f32=0.0;
let mut t4679:f32=0.0;
let mut t4680:f32=0.0;
let mut t4681:f32=0.0;
let mut t4682:f32=0.0;
let mut t4683:f32=0.0;
let mut t4684:f32=0.0;
let mut t4685:f32=0.0;
let mut t4686:bool=false;
let mut t4707:f32=0.0;
let mut t4708:f32=0.0;
let mut t4709:f32=0.0;
let mut t4710:f32=0.0;
let mut t4711:f32=0.0;
let mut t4712:f32=0.0;
let mut t4713:f32=0.0;
let mut t4714:f32=0.0;
let mut t4715:f32=0.0;
let mut t4716:bool=false;
let mut t4737:f32=0.0;
let mut t4738:f32=0.0;
let mut t4739:f32=0.0;
let mut t4740:f32=0.0;
let mut t4741:f32=0.0;
let mut t4742:f32=0.0;
let mut t4743:f32=0.0;
let mut t4744:f32=0.0;
let mut t4745:f32=0.0;
let mut t4746:bool=false;
let mut t4767:f32=0.0;
let mut t4768:f32=0.0;
let mut t4769:f32=0.0;
let mut t4770:f32=0.0;
let mut t4771:f32=0.0;
let mut t4772:f32=0.0;
let mut t4773:f32=0.0;
let mut t4774:f32=0.0;
let mut t4775:f32=0.0;
let mut t4776:bool=false;
let mut t4797:f32=0.0;
let mut t4798:f32=0.0;
let mut t4799:f32=0.0;
let mut t4800:f32=0.0;
let mut t4801:f32=0.0;
let mut t4802:f32=0.0;
let mut t4803:f32=0.0;
let mut t4804:f32=0.0;
let mut t4805:f32=0.0;
let mut t4806:f32=0.0;
let mut t4807:f32=0.0;
let mut t4808:f32=0.0;
let mut t4809:f32=0.0;
let mut t4810:f32=0.0;
let mut t4811:f32=0.0;
let mut t4812:f32=0.0;
let mut t4813:f32=0.0;
let mut t4814:f32=0.0;
let mut t4815:f32=0.0;
let mut t4816:f32=0.0;
let mut t4817:f32=0.0;
let mut t4818:f32=0.0;
let mut t4819:f32=0.0;
let mut t4820:f32=0.0;
let mut t4821:f32=0.0;
let mut t4822:f32=0.0;
let mut t4823:f32=0.0;
let mut t4824:f32=0.0;
let mut t4825:f32=0.0;
let mut t4826:f32=0.0;
let mut t4827:f32=0.0;
let mut t4828:f32=0.0;
let mut t4829:f32=0.0;
let mut t4830:f32=0.0;
let mut t4831:f32=0.0;
let mut t4832:f32=0.0;
let mut t4833:f32=0.0;
let mut t4834:f32=0.0;
let mut t4835:f32=0.0;
let mut t4836:f32=0.0;
let mut t4837:f32=0.0;
let mut t4838:f32=0.0;
let mut t4839:f32=0.0;
let mut t4840:f32=0.0;
let mut t4841:f32=0.0;
let mut t4842:f32=0.0;
let mut t4843:f32=0.0;
let mut t4844:f32=0.0;
let mut t4845:f32=0.0;
let mut t4846:f32=0.0;
let mut t4847:f32=0.0;
let mut t4848:f32=0.0;
let mut t4849:f32=0.0;
let mut t4850:f32=0.0;
let mut t4851:f32=0.0;
let mut t4852:f32=0.0;
let mut t4853:f32=0.0;
let mut t4854:f32=0.0;
let mut t4855:f32=0.0;
let mut t4856:f32=0.0;
let mut t4857:f32=0.0;
let mut t4858:f32=0.0;
let mut t4859:f32=0.0;
let mut t4860:f32=0.0;
let mut t4861:f32=0.0;
let mut t4862:f32=0.0;
let mut t4863:f32=0.0;
let mut t4864:f32=0.0;
let mut t4865:f32=0.0;
let mut t4866:f32=0.0;
let mut t4867:f32=0.0;
let mut t4868:f32=0.0;
let mut t4869:f32=0.0;
let mut t4870:f32=0.0;
let mut t4871:f32=0.0;
let mut t4872:f32=0.0;
let mut t4873:f32=0.0;
let mut t4874:f32=0.0;
let mut t4875:f32=0.0;
let mut t4876:f32=0.0;
let mut t4877:f32=0.0;
let mut t4878:f32=0.0;
let mut t4879:f32=0.0;
let mut t4880:f32=0.0;
let mut t4881:f32=0.0;
let mut t4882:f32=0.0;
let mut t4883:f32=0.0;
let mut t4884:f32=0.0;
let mut t4885:f32=0.0;
let mut t4886:f32=0.0;
let mut t4887:f32=0.0;
let mut t4888:f32=0.0;
let mut t4889:f32=0.0;
let mut t4890:f32=0.0;
let mut t4891:f32=0.0;
let mut t4892:f32=0.0;
let mut t4893:f32=0.0;
let mut t4894:f32=0.0;
let mut t4895:f32=0.0;
let mut t4896:f32=0.0;
let mut t4897:f32=0.0;
let mut t4898:f32=0.0;
let mut t4899:f32=0.0;
let mut t4900:f32=0.0;
let mut t4901:f32=0.0;
let mut t4902:f32=0.0;
let mut t4903:f32=0.0;
let mut t4904:f32=0.0;
let mut t4905:f32=0.0;
let mut t4906:f32=0.0;
let mut t4907:f32=0.0;
let mut t4908:f32=0.0;
let mut t4909:f32=0.0;
let mut t4910:f32=0.0;
let mut t4911:f32=0.0;
let mut t4912:f32=0.0;
let mut t4913:f32=0.0;
let mut t4914:f32=0.0;
let mut t4915:f32=0.0;
let mut t4916:f32=0.0;
let mut t4917:f32=0.0;
let mut t4918:f32=0.0;
let mut t4919:f32=0.0;
let mut t4920:f32=0.0;
let mut t4921:f32=0.0;
let mut t4922:f32=0.0;
let mut t4923:f32=0.0;
let mut t4924:f32=0.0;
let mut t4925:f32=0.0;
let mut t4926:f32=0.0;
let mut t4927:f32=0.0;
let mut t4928:f32=0.0;
let mut t4929:f32=0.0;
let mut t4930:f32=0.0;
let mut t4931:f32=0.0;
let mut t4932:f32=0.0;
let mut t4933:f32=0.0;
let mut t4934:f32=0.0;
let mut t4935:f32=0.0;
let mut t5012:f32=0.0;
let mut t5013:f32=0.0;
let mut t5014:f32=0.0;
let mut t5015:f32=0.0;
let mut t5016:f32=0.0;
let mut t5017:f32=0.0;
let mut t5018:f32=0.0;
let mut t5019:f32=0.0;
let mut t5020:f32=0.0;
let mut t5021:f32=0.0;
let mut t5022:f32=0.0;
let mut t5023:f32=0.0;
let mut t5024:f32=0.0;
let mut t5025:f32=0.0;
let mut t5026:f32=0.0;
let mut t5027:f32=0.0;
let mut t5028:f32=0.0;
let mut t5029:f32=0.0;
let mut t5030:f32=0.0;
let mut t5031:f32=0.0;
let mut t5032:f32=0.0;
let mut t5033:f32=0.0;
let mut t5034:f32=0.0;
let mut t5035:f32=0.0;
let mut t5036:f32=0.0;
let mut t5037:f32=0.0;
let mut t5114:f32=0.0;
let mut t5115:f32=0.0;
let mut t5116:f32=0.0;
let mut t5117:f32=0.0;
let mut t5118:f32=0.0;
let mut t5119:f32=0.0;
let mut t5120:f32=0.0;
let mut t5121:f32=0.0;
let mut t5122:f32=0.0;
let mut t5123:f32=0.0;
let mut t5124:f32=0.0;
let mut t5125:f32=0.0;
let mut t5126:f32=0.0;
let mut t5127:f32=0.0;
let mut t5128:f32=0.0;
let mut t5129:f32=0.0;
let mut t5130:f32=0.0;
let mut t5131:f32=0.0;
let mut t5132:f32=0.0;
let mut t5133:f32=0.0;
let mut t5134:f32=0.0;
let mut t5135:f32=0.0;
let mut t5136:f32=0.0;
let mut t5137:f32=0.0;
let mut t5138:f32=0.0;
let mut t5139:f32=0.0;
let mut t5140:f32=0.0;
let mut t5141:f32=0.0;
let mut t5142:f32=0.0;
let mut t5143:f32=0.0;
let mut t5144:f32=0.0;
let mut t5145:f32=0.0;
let mut t5146:f32=0.0;
let mut t5147:f32=0.0;
let mut t5148:f32=0.0;
let mut t5149:f32=0.0;
let mut t5150:f32=0.0;
let mut t5151:f32=0.0;
let mut t5152:f32=0.0;
let mut t5153:f32=0.0;
let mut t5154:f32=0.0;
let mut t5155:f32=0.0;
let mut t5156:f32=0.0;
let mut t5157:f32=0.0;
let mut t5158:f32=0.0;
let mut t5159:f32=0.0;
let mut t5160:f32=0.0;
let mut t5161:f32=0.0;
let mut t5162:f32=0.0;
let mut t5163:f32=0.0;
let mut t5164:f32=0.0;
let mut t5165:f32=0.0;
let mut t5166:f32=0.0;
let mut t5167:f32=0.0;
let mut t5168:f32=0.0;
let mut t5169:f32=0.0;
let mut t5170:f32=0.0;
let mut t5171:f32=0.0;
let mut t5172:f32=0.0;
let mut t5173:f32=0.0;
let mut t5174:f32=0.0;
let mut t5175:f32=0.0;
let mut t5176:f32=0.0;
let mut t5177:f32=0.0;
let mut t5178:f32=0.0;
let mut t5179:f32=0.0;
let mut t5180:f32=0.0;
let mut t5181:f32=0.0;
let mut t5182:f32=0.0;
let mut t5183:f32=0.0;
let mut t5184:f32=0.0;
let mut t5261:f32=0.0;
let mut t5262:f32=0.0;
let mut t5263:f32=0.0;
let mut t5264:f32=0.0;
let mut t5265:f32=0.0;
let mut t5266:f32=0.0;
let mut t5267:f32=0.0;
let mut t5268:f32=0.0;
let mut t5345:f32=0.0;
let mut t5346:f32=0.0;
let mut t5347:f32=0.0;
let mut t5348:f32=0.0;
let mut t5349:f32=0.0;
let mut t5350:f32=0.0;
let mut t5351:f32=0.0;
let mut t5352:f32=0.0;
let mut t5353:f32=0.0;
let mut t5354:f32=0.0;
let mut t5355:f32=0.0;
let mut t5356:f32=0.0;
let mut t5357:f32=0.0;
let mut t5358:f32=0.0;
let mut t5359:f32=0.0;
let mut t5360:f32=0.0;
let mut t5361:f32=0.0;
let mut t5362:f32=0.0;
let mut t5363:f32=0.0;
let mut t5364:f32=0.0;
let mut t5365:f32=0.0;
let mut t5366:f32=0.0;
let mut t5367:f32=0.0;
let mut t5368:f32=0.0;
let mut t5369:f32=0.0;
let mut t5370:f32=0.0;
let mut t5371:f32=0.0;
let mut t5372:f32=0.0;
let mut t5373:f32=0.0;
let mut t5374:f32=0.0;
let mut t5375:f32=0.0;
let mut t5376:f32=0.0;
let mut t5377:f32=0.0;
let mut t5378:f32=0.0;
let mut t5379:f32=0.0;
let mut t5380:f32=0.0;
let mut t5381:f32=0.0;
let mut t5382:f32=0.0;
let mut t5383:f32=0.0;
let mut t5384:f32=0.0;
let mut t5385:f32=0.0;
let mut t5386:f32=0.0;
let mut t5387:f32=0.0;
let mut t5388:f32=0.0;
let mut t5389:f32=0.0;
let mut t5390:f32=0.0;
let mut t5391:f32=0.0;
let mut t5392:f32=0.0;
let mut t5393:f32=0.0;
let mut t5394:f32=0.0;
let mut t5395:f32=0.0;
let mut t5396:f32=0.0;
let mut t5397:f32=0.0;
let mut t5398:f32=0.0;
let mut t5399:f32=0.0;
let mut t5400:f32=0.0;
let mut t5401:f32=0.0;
let mut t5402:f32=0.0;
let mut t5403:f32=0.0;
let mut t5404:f32=0.0;
let mut t5405:f32=0.0;
let mut t5406:f32=0.0;
let mut t5407:f32=0.0;
let mut t5408:f32=0.0;
let mut t5409:f32=0.0;
let mut t5410:f32=0.0;
let mut t5411:f32=0.0;
let mut t5412:f32=0.0;
let mut t5413:f32=0.0;
let mut t5414:f32=0.0;
let mut t5415:f32=0.0;
let mut t5492:f32=0.0;
let mut t5493:f32=0.0;
let mut t5494:f32=0.0;
let mut t5495:f32=0.0;
let mut t5496:f32=0.0;
let mut t5497:f32=0.0;
let mut t5498:f32=0.0;
let mut t5499:f32=0.0;
let mut t5576:f32=0.0;
let mut t5577:f32=0.0;
let mut t5578:f32=0.0;
let mut t5579:f32=0.0;
let mut t5580:f32=0.0;
let mut t5581:f32=0.0;
let mut t5582:f32=0.0;
let mut t5583:f32=0.0;
let mut t5584:f32=0.0;
let mut t5585:f32=0.0;
let mut t5586:f32=0.0;
let mut t5587:f32=0.0;
let mut t5588:f32=0.0;
let mut t5589:f32=0.0;
let mut t5590:f32=0.0;
let mut t5591:f32=0.0;
let mut t5592:f32=0.0;
let mut t5593:f32=0.0;
let mut t5594:f32=0.0;
let mut t5595:f32=0.0;
let mut t5596:f32=0.0;
let mut t5597:f32=0.0;
let mut t5598:f32=0.0;
let mut t5599:f32=0.0;
let mut t5600:f32=0.0;
let mut t5601:f32=0.0;
let mut t5602:f32=0.0;
let mut t5603:f32=0.0;
let mut t5604:f32=0.0;
let mut t5605:f32=0.0;
let mut t5606:f32=0.0;
let mut t5607:f32=0.0;
let mut t5608:f32=0.0;
let mut t5609:f32=0.0;
let mut t5610:f32=0.0;
let mut t5611:f32=0.0;
let mut t5612:f32=0.0;
let mut t5613:f32=0.0;
let mut t5614:f32=0.0;
let mut t5615:f32=0.0;
let mut t5616:f32=0.0;
let mut t5617:f32=0.0;
let mut t5618:f32=0.0;
let mut t5619:f32=0.0;
let mut t5620:f32=0.0;
let mut t5621:f32=0.0;
let mut t5622:f32=0.0;
let mut t5623:f32=0.0;
let mut t5624:f32=0.0;
let mut t5625:f32=0.0;
let mut t5626:f32=0.0;
let mut t5627:f32=0.0;
let mut t5628:f32=0.0;
let mut t5629:f32=0.0;
let mut t5630:f32=0.0;
let mut t5631:f32=0.0;
let mut t5632:f32=0.0;
let mut t5633:f32=0.0;
let mut t5634:f32=0.0;
let mut t5635:f32=0.0;
let mut t5636:f32=0.0;
let mut t5637:f32=0.0;
let mut t5638:f32=0.0;
let mut t5639:f32=0.0;
let mut t5640:f32=0.0;
let mut t5641:f32=0.0;
let mut t5642:f32=0.0;
let mut t5643:f32=0.0;
let mut t5644:f32=0.0;
let mut t5645:f32=0.0;
let mut t5646:f32=0.0;
let mut t5723:f32=0.0;
let mut t5724:f32=0.0;
let mut t5725:f32=0.0;
let mut t5726:f32=0.0;
let mut t5727:f32=0.0;
let mut t5728:f32=0.0;
let mut t5729:f32=0.0;
let mut t5730:f32=0.0;
let mut t5807:f32=0.0;
let mut t5808:f32=0.0;
let mut t5809:f32=0.0;
let mut t5810:f32=0.0;
let mut t5811:f32=0.0;
let mut t5812:f32=0.0;
let mut t5813:f32=0.0;
let mut t5814:f32=0.0;
let mut t5815:f32=0.0;
let mut t5816:f32=0.0;
let mut t5817:f32=0.0;
let mut t5818:f32=0.0;
let mut t5819:f32=0.0;
let mut t5820:f32=0.0;
let mut t5821:f32=0.0;
let mut t5822:f32=0.0;
let mut t5823:f32=0.0;
let mut t5824:f32=0.0;
let mut t5825:f32=0.0;
let mut t5826:f32=0.0;
let mut t5827:f32=0.0;
let mut t5828:f32=0.0;
let mut t5829:f32=0.0;
let mut t5830:f32=0.0;
let mut t5831:f32=0.0;
let mut t5832:f32=0.0;
let mut t5833:f32=0.0;
let mut t5834:f32=0.0;
let mut t5835:f32=0.0;
let mut t5836:f32=0.0;
let mut t5837:f32=0.0;
let mut t5838:f32=0.0;
let mut t5839:f32=0.0;
let mut t5840:f32=0.0;
let mut t5841:f32=0.0;
let mut t5842:f32=0.0;
let mut t5843:f32=0.0;
let mut t5844:f32=0.0;
let mut t5845:f32=0.0;
let mut t5846:f32=0.0;
let mut t5847:f32=0.0;
let mut t5848:f32=0.0;
let mut t5849:f32=0.0;
let mut t5850:f32=0.0;
let mut t5851:f32=0.0;
let mut t5852:f32=0.0;
let mut t5853:f32=0.0;
let mut t5854:f32=0.0;
let mut t5855:f32=0.0;
let mut t5856:f32=0.0;
let mut t5857:f32=0.0;
let mut t5858:f32=0.0;
let mut t5859:f32=0.0;
let mut t5860:f32=0.0;
let mut t5861:f32=0.0;
let mut t5862:f32=0.0;
let mut t5863:f32=0.0;
let mut t5864:f32=0.0;
let mut t5865:f32=0.0;
let mut t5866:f32=0.0;
let mut t5867:f32=0.0;
let mut t5868:f32=0.0;
let mut t5869:f32=0.0;
let mut t5870:f32=0.0;
let mut t5871:f32=0.0;
let mut t5872:f32=0.0;
let mut t5873:f32=0.0;
let mut t5874:f32=0.0;
let mut t5875:f32=0.0;
let mut t5876:f32=0.0;
let mut t5877:f32=0.0;
let mut t5954:f32=0.0;
let mut t5955:f32=0.0;
let mut t5956:f32=0.0;
let mut t5957:f32=0.0;
let mut t5958:f32=0.0;
let mut t5959:f32=0.0;
let mut t5960:f32=0.0;
let mut t5961:f32=0.0;
let mut t6038:f32=0.0;
let mut t6039:f32=0.0;
let mut t6040:f32=0.0;
let mut t6041:f32=0.0;
let mut t6042:f32=0.0;
let mut t6043:f32=0.0;
let mut t6044:f32=0.0;
let mut t6045:f32=0.0;
let mut t6046:f32=0.0;
let mut t6047:f32=0.0;
let mut t6048:f32=0.0;
let mut t6049:f32=0.0;
let mut t6050:f32=0.0;
let mut t6051:f32=0.0;
let mut t6052:f32=0.0;
let mut t6053:f32=0.0;
let mut t6054:f32=0.0;
let mut t6055:f32=0.0;
let mut t6056:f32=0.0;
let mut t6057:f32=0.0;
let mut t6058:f32=0.0;
let mut t6059:f32=0.0;
let mut t6060:f32=0.0;
let mut t6061:f32=0.0;
let mut t6062:f32=0.0;
let mut t6063:f32=0.0;
let mut t6064:f32=0.0;
let mut t6065:f32=0.0;
let mut t6066:f32=0.0;
let mut t6067:f32=0.0;
let mut t6068:f32=0.0;
let mut t6069:f32=0.0;
let mut t6070:f32=0.0;
let mut t6071:f32=0.0;
let mut t6072:f32=0.0;
let mut t6073:f32=0.0;
let mut t6074:f32=0.0;
let mut t6075:f32=0.0;
let mut t6076:f32=0.0;
let mut t6077:f32=0.0;
let mut t6078:f32=0.0;
let mut t6079:f32=0.0;
let mut t6080:f32=0.0;
let mut t6081:f32=0.0;
let mut t6082:f32=0.0;
let mut t6083:f32=0.0;
let mut t6084:f32=0.0;
let mut t6085:f32=0.0;
let mut t6086:f32=0.0;
let mut t6087:f32=0.0;
let mut t6088:f32=0.0;
let mut t6089:f32=0.0;
let mut t6090:f32=0.0;
let mut t6091:f32=0.0;
let mut t6092:f32=0.0;
let mut t6093:f32=0.0;
let mut t6094:f32=0.0;
let mut t6095:f32=0.0;
let mut t6096:f32=0.0;
let mut t6097:f32=0.0;
let mut t6098:f32=0.0;
let mut t6099:f32=0.0;
let mut t6100:f32=0.0;
let mut t6101:f32=0.0;
let mut t6102:f32=0.0;
let mut t6103:f32=0.0;
let mut t6104:f32=0.0;
let mut t6105:f32=0.0;
let mut t6106:f32=0.0;
let mut t6183:f32=0.0;
let mut t6184:f32=0.0;
let mut t6185:f32=0.0;
let mut t6186:f32=0.0;
let mut t6187:f32=0.0;
let mut t6188:f32=0.0;
let mut t6189:f32=0.0;
let mut t6190:f32=0.0;
let mut t6191:f32=0.0;
let mut t6192:f32=0.0;
let mut t6193:f32=0.0;
let mut t6194:f32=0.0;
let mut t6195:f32=0.0;
let mut t6196:f32=0.0;
let mut t6197:f32=0.0;
let mut t6198:f32=0.0;
let mut t6199:f32=0.0;
let mut t6200:f32=0.0;
let mut t6201:f32=0.0;
let mut t6202:f32=0.0;
let mut t6203:f32=0.0;
let mut t6204:f32=0.0;
let mut t6205:f32=0.0;
let mut t6206:f32=0.0;
let mut t6207:f32=0.0;
let mut t6208:f32=0.0;
let mut t6209:f32=0.0;
let mut t6210:f32=0.0;
let mut t6211:f32=0.0;
let mut t6212:f32=0.0;
let mut t6213:f32=0.0;
let mut t6214:f32=0.0;
let mut t6215:f32=0.0;
let mut t6216:f32=0.0;
let mut t6217:f32=0.0;
let mut t6218:f32=0.0;
let mut t6219:f32=0.0;
let mut t6220:f32=0.0;
let mut t6221:f32=0.0;
let mut t6222:f32=0.0;
let mut t6223:f32=0.0;
let mut t6224:f32=0.0;
let mut t6225:f32=0.0;
let mut t6226:f32=0.0;
let mut t6227:f32=0.0;
let mut t6228:f32=0.0;
let mut t6229:f32=0.0;
let mut t6230:f32=0.0;
let mut t6231:f32=0.0;
let mut t6232:f32=0.0;
let mut t6233:f32=0.0;
let mut t6234:f32=0.0;
let mut t6235:f32=0.0;
let mut t6236:f32=0.0;
let mut t6237:f32=0.0;
let mut t6238:f32=0.0;
let mut t6239:f32=0.0;
let mut t6240:f32=0.0;
let mut t6241:f32=0.0;
let mut t6242:f32=0.0;
let mut t6243:f32=0.0;
let mut t6244:f32=0.0;
let mut t6245:f32=0.0;
let mut t6246:f32=0.0;
let mut t6247:f32=0.0;
let mut t6248:f32=0.0;
let mut t6249:f32=0.0;
let mut t6250:f32=0.0;
let mut t6251:f32=0.0;
let mut t6328:f32=0.0;
let mut t6329:f32=0.0;
let mut t6330:f32=0.0;
let mut t6331:f32=0.0;
let mut t6332:f32=0.0;
let mut t6333:f32=0.0;
let mut t6334:f32=0.0;
let mut t6335:f32=0.0;
let mut t6336:f32=0.0;
let mut t6337:f32=0.0;
let mut t6338:f32=0.0;
let mut t6339:f32=0.0;
let mut t6340:f32=0.0;
let mut t6341:f32=0.0;
let mut t6342:f32=0.0;
let mut t6343:f32=0.0;
let mut t6344:f32=0.0;
let mut t6345:f32=0.0;
let mut t6346:f32=0.0;
let mut t6347:f32=0.0;
let mut t6348:f32=0.0;
let mut t6349:f32=0.0;
let mut t6350:f32=0.0;
let mut t6351:f32=0.0;
let mut t6352:f32=0.0;
let mut t6353:f32=0.0;
let mut t6354:f32=0.0;
let mut t6355:f32=0.0;
let mut t6356:f32=0.0;
let mut t6357:f32=0.0;
let mut t6358:f32=0.0;
let mut t6359:f32=0.0;
let mut t6360:f32=0.0;
let mut t6361:f32=0.0;
let mut t6362:f32=0.0;
let mut t6363:f32=0.0;
let mut t6364:f32=0.0;
let mut t6365:f32=0.0;
let mut t6366:f32=0.0;
let mut t6367:f32=0.0;
let mut t6368:f32=0.0;
let mut t6369:f32=0.0;
let mut t6370:f32=0.0;
let mut t6371:f32=0.0;
let mut t6372:f32=0.0;
let mut t6373:f32=0.0;
let mut t6374:f32=0.0;
let mut t6375:f32=0.0;
let mut t6376:f32=0.0;
let mut t6377:f32=0.0;
let mut t6378:f32=0.0;
let mut t6379:f32=0.0;
let mut t6380:f32=0.0;
let mut t6381:f32=0.0;
let mut t6382:f32=0.0;
let mut t6383:f32=0.0;
let mut t6384:f32=0.0;
let mut t6385:f32=0.0;
let mut t6386:f32=0.0;
let mut t6387:f32=0.0;
let mut t6388:f32=0.0;
let mut t6389:f32=0.0;
let mut t6390:f32=0.0;
let mut t6391:f32=0.0;
let mut t6392:f32=0.0;
let mut t6393:f32=0.0;
let mut t6394:f32=0.0;
let mut t6395:f32=0.0;
let mut t6396:f32=0.0;
let mut t4936:f32=0.0;
let mut t4937:f32=0.0;
let mut c4938:u8=0;
let mut t4939:f32=0.0;
let mut t4940:f32=0.0;
let mut t4941:f32=0.0;
let mut t4942:f32=0.0;
let mut t4943:f32=0.0;
let mut t4944:f32=0.0;
let mut t4945:f32=0.0;
let mut t4946:f32=0.0;
let mut t4947:f32=0.0;
let mut t4948:f32=0.0;
let mut t4949:f32=0.0;
let mut t4950:f32=0.0;
let mut t4951:f32=0.0;
let mut t4952:f32=0.0;
let mut t4953:f32=0.0;
let mut t4954:f32=0.0;
let mut t4955:f32=0.0;
let mut t4956:f32=0.0;
let mut t4957:f32=0.0;
let mut t4958:f32=0.0;
let mut t4959:f32=0.0;
let mut t4960:f32=0.0;
let mut t4961:f32=0.0;
let mut c4962:u8=0;
let mut t4963:f32=0.0;
let mut t4964:f32=0.0;
let mut t4965:f32=0.0;
let mut t4966:f32=0.0;
let mut t4967:f32=0.0;
let mut t4968:f32=0.0;
let mut t4969:f32=0.0;
let mut t4970:f32=0.0;
let mut t4971:f32=0.0;
let mut t4972:f32=0.0;
let mut t4973:f32=0.0;
let mut t4974:f32=0.0;
let mut t4975:f32=0.0;
let mut t4976:f32=0.0;
let mut t4977:f32=0.0;
let mut t4978:f32=0.0;
let mut t4979:f32=0.0;
let mut t4980:f32=0.0;
let mut t4981:f32=0.0;
let mut t4982:f32=0.0;
let mut t4983:f32=0.0;
let mut t4984:f32=0.0;
let mut t4985:f32=0.0;
let mut c4986:u8=0;
let mut t4987:f32=0.0;
let mut t4988:f32=0.0;
let mut t4989:f32=0.0;
let mut t4990:f32=0.0;
let mut t4991:f32=0.0;
let mut t4992:f32=0.0;
let mut t4993:f32=0.0;
let mut t4994:f32=0.0;
let mut t4995:f32=0.0;
let mut t4996:f32=0.0;
let mut t4997:f32=0.0;
let mut t4998:f32=0.0;
let mut t4999:f32=0.0;
let mut t5000:f32=0.0;
let mut t5001:f32=0.0;
let mut t5002:f32=0.0;
let mut t5003:f32=0.0;
let mut t5004:f32=0.0;
let mut t5005:f32=0.0;
let mut t5006:f32=0.0;
let mut t5007:f32=0.0;
let mut t5008:f32=0.0;
let mut t5009:f32=0.0;
let mut t5010:f32=0.0;
let mut t5011:f32=0.0;
let mut t5038:f32=0.0;
let mut t5039:f32=0.0;
let mut c5040:u8=0;
let mut t5041:f32=0.0;
let mut t5042:f32=0.0;
let mut t5043:f32=0.0;
let mut t5044:f32=0.0;
let mut t5045:f32=0.0;
let mut t5046:f32=0.0;
let mut t5047:f32=0.0;
let mut t5048:f32=0.0;
let mut t5049:f32=0.0;
let mut t5050:f32=0.0;
let mut t5051:f32=0.0;
let mut t5052:f32=0.0;
let mut t5053:f32=0.0;
let mut t5054:f32=0.0;
let mut t5055:f32=0.0;
let mut t5056:f32=0.0;
let mut t5057:f32=0.0;
let mut t5058:f32=0.0;
let mut t5059:f32=0.0;
let mut t5060:f32=0.0;
let mut t5061:f32=0.0;
let mut t5062:f32=0.0;
let mut t5063:f32=0.0;
let mut c5064:u8=0;
let mut t5065:f32=0.0;
let mut t5066:f32=0.0;
let mut t5067:f32=0.0;
let mut t5068:f32=0.0;
let mut t5069:f32=0.0;
let mut t5070:f32=0.0;
let mut t5071:f32=0.0;
let mut t5072:f32=0.0;
let mut t5073:f32=0.0;
let mut t5074:f32=0.0;
let mut t5075:f32=0.0;
let mut t5076:f32=0.0;
let mut t5077:f32=0.0;
let mut t5078:f32=0.0;
let mut t5079:f32=0.0;
let mut t5080:f32=0.0;
let mut t5081:f32=0.0;
let mut t5082:f32=0.0;
let mut t5083:f32=0.0;
let mut t5084:f32=0.0;
let mut t5085:f32=0.0;
let mut t5086:f32=0.0;
let mut t5087:f32=0.0;
let mut c5088:u8=0;
let mut t5089:f32=0.0;
let mut t5090:f32=0.0;
let mut t5091:f32=0.0;
let mut t5092:f32=0.0;
let mut t5093:f32=0.0;
let mut t5094:f32=0.0;
let mut t5095:f32=0.0;
let mut t5096:f32=0.0;
let mut t5097:f32=0.0;
let mut t5098:f32=0.0;
let mut t5099:f32=0.0;
let mut t5100:f32=0.0;
let mut t5101:f32=0.0;
let mut t5102:f32=0.0;
let mut t5103:f32=0.0;
let mut t5104:f32=0.0;
let mut t5105:f32=0.0;
let mut t5106:f32=0.0;
let mut t5107:f32=0.0;
let mut t5108:f32=0.0;
let mut t5109:f32=0.0;
let mut t5110:f32=0.0;
let mut t5111:f32=0.0;
let mut t5112:f32=0.0;
let mut t5113:f32=0.0;
let mut t5185:f32=0.0;
let mut t5186:f32=0.0;
let mut c5187:u8=0;
let mut t5188:f32=0.0;
let mut t5189:f32=0.0;
let mut t5190:f32=0.0;
let mut t5191:f32=0.0;
let mut t5192:f32=0.0;
let mut t5193:f32=0.0;
let mut t5194:f32=0.0;
let mut t5195:f32=0.0;
let mut t5196:f32=0.0;
let mut t5197:f32=0.0;
let mut t5198:f32=0.0;
let mut t5199:f32=0.0;
let mut t5200:f32=0.0;
let mut t5201:f32=0.0;
let mut t5202:f32=0.0;
let mut t5203:f32=0.0;
let mut t5204:f32=0.0;
let mut t5205:f32=0.0;
let mut t5206:f32=0.0;
let mut t5207:f32=0.0;
let mut t5208:f32=0.0;
let mut t5209:f32=0.0;
let mut t5210:f32=0.0;
let mut c5211:u8=0;
let mut t5212:f32=0.0;
let mut t5213:f32=0.0;
let mut t5214:f32=0.0;
let mut t5215:f32=0.0;
let mut t5216:f32=0.0;
let mut t5217:f32=0.0;
let mut t5218:f32=0.0;
let mut t5219:f32=0.0;
let mut t5220:f32=0.0;
let mut t5221:f32=0.0;
let mut t5222:f32=0.0;
let mut t5223:f32=0.0;
let mut t5224:f32=0.0;
let mut t5225:f32=0.0;
let mut t5226:f32=0.0;
let mut t5227:f32=0.0;
let mut t5228:f32=0.0;
let mut t5229:f32=0.0;
let mut t5230:f32=0.0;
let mut t5231:f32=0.0;
let mut t5232:f32=0.0;
let mut t5233:f32=0.0;
let mut t5234:f32=0.0;
let mut c5235:u8=0;
let mut t5236:f32=0.0;
let mut t5237:f32=0.0;
let mut t5238:f32=0.0;
let mut t5239:f32=0.0;
let mut t5240:f32=0.0;
let mut t5241:f32=0.0;
let mut t5242:f32=0.0;
let mut t5243:f32=0.0;
let mut t5244:f32=0.0;
let mut t5245:f32=0.0;
let mut t5246:f32=0.0;
let mut t5247:f32=0.0;
let mut t5248:f32=0.0;
let mut t5249:f32=0.0;
let mut t5250:f32=0.0;
let mut t5251:f32=0.0;
let mut t5252:f32=0.0;
let mut t5253:f32=0.0;
let mut t5254:f32=0.0;
let mut t5255:f32=0.0;
let mut t5256:f32=0.0;
let mut t5257:f32=0.0;
let mut t5258:f32=0.0;
let mut t5259:f32=0.0;
let mut t5260:f32=0.0;
let mut t5269:f32=0.0;
let mut t5270:f32=0.0;
let mut c5271:u8=0;
let mut t5272:f32=0.0;
let mut t5273:f32=0.0;
let mut t5274:f32=0.0;
let mut t5275:f32=0.0;
let mut t5276:f32=0.0;
let mut t5277:f32=0.0;
let mut t5278:f32=0.0;
let mut t5279:f32=0.0;
let mut t5280:f32=0.0;
let mut t5281:f32=0.0;
let mut t5282:f32=0.0;
let mut t5283:f32=0.0;
let mut t5284:f32=0.0;
let mut t5285:f32=0.0;
let mut t5286:f32=0.0;
let mut t5287:f32=0.0;
let mut t5288:f32=0.0;
let mut t5289:f32=0.0;
let mut t5290:f32=0.0;
let mut t5291:f32=0.0;
let mut t5292:f32=0.0;
let mut t5293:f32=0.0;
let mut t5294:f32=0.0;
let mut c5295:u8=0;
let mut t5296:f32=0.0;
let mut t5297:f32=0.0;
let mut t5298:f32=0.0;
let mut t5299:f32=0.0;
let mut t5300:f32=0.0;
let mut t5301:f32=0.0;
let mut t5302:f32=0.0;
let mut t5303:f32=0.0;
let mut t5304:f32=0.0;
let mut t5305:f32=0.0;
let mut t5306:f32=0.0;
let mut t5307:f32=0.0;
let mut t5308:f32=0.0;
let mut t5309:f32=0.0;
let mut t5310:f32=0.0;
let mut t5311:f32=0.0;
let mut t5312:f32=0.0;
let mut t5313:f32=0.0;
let mut t5314:f32=0.0;
let mut t5315:f32=0.0;
let mut t5316:f32=0.0;
let mut t5317:f32=0.0;
let mut t5318:f32=0.0;
let mut c5319:u8=0;
let mut t5320:f32=0.0;
let mut t5321:f32=0.0;
let mut t5322:f32=0.0;
let mut t5323:f32=0.0;
let mut t5324:f32=0.0;
let mut t5325:f32=0.0;
let mut t5326:f32=0.0;
let mut t5327:f32=0.0;
let mut t5328:f32=0.0;
let mut t5329:f32=0.0;
let mut t5330:f32=0.0;
let mut t5331:f32=0.0;
let mut t5332:f32=0.0;
let mut t5333:f32=0.0;
let mut t5334:f32=0.0;
let mut t5335:f32=0.0;
let mut t5336:f32=0.0;
let mut t5337:f32=0.0;
let mut t5338:f32=0.0;
let mut t5339:f32=0.0;
let mut t5340:f32=0.0;
let mut t5341:f32=0.0;
let mut t5342:f32=0.0;
let mut t5343:f32=0.0;
let mut t5344:f32=0.0;
let mut t5416:f32=0.0;
let mut t5417:f32=0.0;
let mut c5418:u8=0;
let mut t5419:f32=0.0;
let mut t5420:f32=0.0;
let mut t5421:f32=0.0;
let mut t5422:f32=0.0;
let mut t5423:f32=0.0;
let mut t5424:f32=0.0;
let mut t5425:f32=0.0;
let mut t5426:f32=0.0;
let mut t5427:f32=0.0;
let mut t5428:f32=0.0;
let mut t5429:f32=0.0;
let mut t5430:f32=0.0;
let mut t5431:f32=0.0;
let mut t5432:f32=0.0;
let mut t5433:f32=0.0;
let mut t5434:f32=0.0;
let mut t5435:f32=0.0;
let mut t5436:f32=0.0;
let mut t5437:f32=0.0;
let mut t5438:f32=0.0;
let mut t5439:f32=0.0;
let mut t5440:f32=0.0;
let mut t5441:f32=0.0;
let mut c5442:u8=0;
let mut t5443:f32=0.0;
let mut t5444:f32=0.0;
let mut t5445:f32=0.0;
let mut t5446:f32=0.0;
let mut t5447:f32=0.0;
let mut t5448:f32=0.0;
let mut t5449:f32=0.0;
let mut t5450:f32=0.0;
let mut t5451:f32=0.0;
let mut t5452:f32=0.0;
let mut t5453:f32=0.0;
let mut t5454:f32=0.0;
let mut t5455:f32=0.0;
let mut t5456:f32=0.0;
let mut t5457:f32=0.0;
let mut t5458:f32=0.0;
let mut t5459:f32=0.0;
let mut t5460:f32=0.0;
let mut t5461:f32=0.0;
let mut t5462:f32=0.0;
let mut t5463:f32=0.0;
let mut t5464:f32=0.0;
let mut t5465:f32=0.0;
let mut c5466:u8=0;
let mut t5467:f32=0.0;
let mut t5468:f32=0.0;
let mut t5469:f32=0.0;
let mut t5470:f32=0.0;
let mut t5471:f32=0.0;
let mut t5472:f32=0.0;
let mut t5473:f32=0.0;
let mut t5474:f32=0.0;
let mut t5475:f32=0.0;
let mut t5476:f32=0.0;
let mut t5477:f32=0.0;
let mut t5478:f32=0.0;
let mut t5479:f32=0.0;
let mut t5480:f32=0.0;
let mut t5481:f32=0.0;
let mut t5482:f32=0.0;
let mut t5483:f32=0.0;
let mut t5484:f32=0.0;
let mut t5485:f32=0.0;
let mut t5486:f32=0.0;
let mut t5487:f32=0.0;
let mut t5488:f32=0.0;
let mut t5489:f32=0.0;
let mut t5490:f32=0.0;
let mut t5491:f32=0.0;
let mut t5500:f32=0.0;
let mut t5501:f32=0.0;
let mut c5502:u8=0;
let mut t5503:f32=0.0;
let mut t5504:f32=0.0;
let mut t5505:f32=0.0;
let mut t5506:f32=0.0;
let mut t5507:f32=0.0;
let mut t5508:f32=0.0;
let mut t5509:f32=0.0;
let mut t5510:f32=0.0;
let mut t5511:f32=0.0;
let mut t5512:f32=0.0;
let mut t5513:f32=0.0;
let mut t5514:f32=0.0;
let mut t5515:f32=0.0;
let mut t5516:f32=0.0;
let mut t5517:f32=0.0;
let mut t5518:f32=0.0;
let mut t5519:f32=0.0;
let mut t5520:f32=0.0;
let mut t5521:f32=0.0;
let mut t5522:f32=0.0;
let mut t5523:f32=0.0;
let mut t5524:f32=0.0;
let mut t5525:f32=0.0;
let mut c5526:u8=0;
let mut t5527:f32=0.0;
let mut t5528:f32=0.0;
let mut t5529:f32=0.0;
let mut t5530:f32=0.0;
let mut t5531:f32=0.0;
let mut t5532:f32=0.0;
let mut t5533:f32=0.0;
let mut t5534:f32=0.0;
let mut t5535:f32=0.0;
let mut t5536:f32=0.0;
let mut t5537:f32=0.0;
let mut t5538:f32=0.0;
let mut t5539:f32=0.0;
let mut t5540:f32=0.0;
let mut t5541:f32=0.0;
let mut t5542:f32=0.0;
let mut t5543:f32=0.0;
let mut t5544:f32=0.0;
let mut t5545:f32=0.0;
let mut t5546:f32=0.0;
let mut t5547:f32=0.0;
let mut t5548:f32=0.0;
let mut t5549:f32=0.0;
let mut c5550:u8=0;
let mut t5551:f32=0.0;
let mut t5552:f32=0.0;
let mut t5553:f32=0.0;
let mut t5554:f32=0.0;
let mut t5555:f32=0.0;
let mut t5556:f32=0.0;
let mut t5557:f32=0.0;
let mut t5558:f32=0.0;
let mut t5559:f32=0.0;
let mut t5560:f32=0.0;
let mut t5561:f32=0.0;
let mut t5562:f32=0.0;
let mut t5563:f32=0.0;
let mut t5564:f32=0.0;
let mut t5565:f32=0.0;
let mut t5566:f32=0.0;
let mut t5567:f32=0.0;
let mut t5568:f32=0.0;
let mut t5569:f32=0.0;
let mut t5570:f32=0.0;
let mut t5571:f32=0.0;
let mut t5572:f32=0.0;
let mut t5573:f32=0.0;
let mut t5574:f32=0.0;
let mut t5575:f32=0.0;
let mut t5647:f32=0.0;
let mut t5648:f32=0.0;
let mut c5649:u8=0;
let mut t5650:f32=0.0;
let mut t5651:f32=0.0;
let mut t5652:f32=0.0;
let mut t5653:f32=0.0;
let mut t5654:f32=0.0;
let mut t5655:f32=0.0;
let mut t5656:f32=0.0;
let mut t5657:f32=0.0;
let mut t5658:f32=0.0;
let mut t5659:f32=0.0;
let mut t5660:f32=0.0;
let mut t5661:f32=0.0;
let mut t5662:f32=0.0;
let mut t5663:f32=0.0;
let mut t5664:f32=0.0;
let mut t5665:f32=0.0;
let mut t5666:f32=0.0;
let mut t5667:f32=0.0;
let mut t5668:f32=0.0;
let mut t5669:f32=0.0;
let mut t5670:f32=0.0;
let mut t5671:f32=0.0;
let mut t5672:f32=0.0;
let mut c5673:u8=0;
let mut t5674:f32=0.0;
let mut t5675:f32=0.0;
let mut t5676:f32=0.0;
let mut t5677:f32=0.0;
let mut t5678:f32=0.0;
let mut t5679:f32=0.0;
let mut t5680:f32=0.0;
let mut t5681:f32=0.0;
let mut t5682:f32=0.0;
let mut t5683:f32=0.0;
let mut t5684:f32=0.0;
let mut t5685:f32=0.0;
let mut t5686:f32=0.0;
let mut t5687:f32=0.0;
let mut t5688:f32=0.0;
let mut t5689:f32=0.0;
let mut t5690:f32=0.0;
let mut t5691:f32=0.0;
let mut t5692:f32=0.0;
let mut t5693:f32=0.0;
let mut t5694:f32=0.0;
let mut t5695:f32=0.0;
let mut t5696:f32=0.0;
let mut c5697:u8=0;
let mut t5698:f32=0.0;
let mut t5699:f32=0.0;
let mut t5700:f32=0.0;
let mut t5701:f32=0.0;
let mut t5702:f32=0.0;
let mut t5703:f32=0.0;
let mut t5704:f32=0.0;
let mut t5705:f32=0.0;
let mut t5706:f32=0.0;
let mut t5707:f32=0.0;
let mut t5708:f32=0.0;
let mut t5709:f32=0.0;
let mut t5710:f32=0.0;
let mut t5711:f32=0.0;
let mut t5712:f32=0.0;
let mut t5713:f32=0.0;
let mut t5714:f32=0.0;
let mut t5715:f32=0.0;
let mut t5716:f32=0.0;
let mut t5717:f32=0.0;
let mut t5718:f32=0.0;
let mut t5719:f32=0.0;
let mut t5720:f32=0.0;
let mut t5721:f32=0.0;
let mut t5722:f32=0.0;
let mut t5731:f32=0.0;
let mut t5732:f32=0.0;
let mut c5733:u8=0;
let mut t5734:f32=0.0;
let mut t5735:f32=0.0;
let mut t5736:f32=0.0;
let mut t5737:f32=0.0;
let mut t5738:f32=0.0;
let mut t5739:f32=0.0;
let mut t5740:f32=0.0;
let mut t5741:f32=0.0;
let mut t5742:f32=0.0;
let mut t5743:f32=0.0;
let mut t5744:f32=0.0;
let mut t5745:f32=0.0;
let mut t5746:f32=0.0;
let mut t5747:f32=0.0;
let mut t5748:f32=0.0;
let mut t5749:f32=0.0;
let mut t5750:f32=0.0;
let mut t5751:f32=0.0;
let mut t5752:f32=0.0;
let mut t5753:f32=0.0;
let mut t5754:f32=0.0;
let mut t5755:f32=0.0;
let mut t5756:f32=0.0;
let mut c5757:u8=0;
let mut t5758:f32=0.0;
let mut t5759:f32=0.0;
let mut t5760:f32=0.0;
let mut t5761:f32=0.0;
let mut t5762:f32=0.0;
let mut t5763:f32=0.0;
let mut t5764:f32=0.0;
let mut t5765:f32=0.0;
let mut t5766:f32=0.0;
let mut t5767:f32=0.0;
let mut t5768:f32=0.0;
let mut t5769:f32=0.0;
let mut t5770:f32=0.0;
let mut t5771:f32=0.0;
let mut t5772:f32=0.0;
let mut t5773:f32=0.0;
let mut t5774:f32=0.0;
let mut t5775:f32=0.0;
let mut t5776:f32=0.0;
let mut t5777:f32=0.0;
let mut t5778:f32=0.0;
let mut t5779:f32=0.0;
let mut t5780:f32=0.0;
let mut c5781:u8=0;
let mut t5782:f32=0.0;
let mut t5783:f32=0.0;
let mut t5784:f32=0.0;
let mut t5785:f32=0.0;
let mut t5786:f32=0.0;
let mut t5787:f32=0.0;
let mut t5788:f32=0.0;
let mut t5789:f32=0.0;
let mut t5790:f32=0.0;
let mut t5791:f32=0.0;
let mut t5792:f32=0.0;
let mut t5793:f32=0.0;
let mut t5794:f32=0.0;
let mut t5795:f32=0.0;
let mut t5796:f32=0.0;
let mut t5797:f32=0.0;
let mut t5798:f32=0.0;
let mut t5799:f32=0.0;
let mut t5800:f32=0.0;
let mut t5801:f32=0.0;
let mut t5802:f32=0.0;
let mut t5803:f32=0.0;
let mut t5804:f32=0.0;
let mut t5805:f32=0.0;
let mut t5806:f32=0.0;
let mut t5878:f32=0.0;
let mut t5879:f32=0.0;
let mut c5880:u8=0;
let mut t5881:f32=0.0;
let mut t5882:f32=0.0;
let mut t5883:f32=0.0;
let mut t5884:f32=0.0;
let mut t5885:f32=0.0;
let mut t5886:f32=0.0;
let mut t5887:f32=0.0;
let mut t5888:f32=0.0;
let mut t5889:f32=0.0;
let mut t5890:f32=0.0;
let mut t5891:f32=0.0;
let mut t5892:f32=0.0;
let mut t5893:f32=0.0;
let mut t5894:f32=0.0;
let mut t5895:f32=0.0;
let mut t5896:f32=0.0;
let mut t5897:f32=0.0;
let mut t5898:f32=0.0;
let mut t5899:f32=0.0;
let mut t5900:f32=0.0;
let mut t5901:f32=0.0;
let mut t5902:f32=0.0;
let mut t5903:f32=0.0;
let mut c5904:u8=0;
let mut t5905:f32=0.0;
let mut t5906:f32=0.0;
let mut t5907:f32=0.0;
let mut t5908:f32=0.0;
let mut t5909:f32=0.0;
let mut t5910:f32=0.0;
let mut t5911:f32=0.0;
let mut t5912:f32=0.0;
let mut t5913:f32=0.0;
let mut t5914:f32=0.0;
let mut t5915:f32=0.0;
let mut t5916:f32=0.0;
let mut t5917:f32=0.0;
let mut t5918:f32=0.0;
let mut t5919:f32=0.0;
let mut t5920:f32=0.0;
let mut t5921:f32=0.0;
let mut t5922:f32=0.0;
let mut t5923:f32=0.0;
let mut t5924:f32=0.0;
let mut t5925:f32=0.0;
let mut t5926:f32=0.0;
let mut t5927:f32=0.0;
let mut c5928:u8=0;
let mut t5929:f32=0.0;
let mut t5930:f32=0.0;
let mut t5931:f32=0.0;
let mut t5932:f32=0.0;
let mut t5933:f32=0.0;
let mut t5934:f32=0.0;
let mut t5935:f32=0.0;
let mut t5936:f32=0.0;
let mut t5937:f32=0.0;
let mut t5938:f32=0.0;
let mut t5939:f32=0.0;
let mut t5940:f32=0.0;
let mut t5941:f32=0.0;
let mut t5942:f32=0.0;
let mut t5943:f32=0.0;
let mut t5944:f32=0.0;
let mut t5945:f32=0.0;
let mut t5946:f32=0.0;
let mut t5947:f32=0.0;
let mut t5948:f32=0.0;
let mut t5949:f32=0.0;
let mut t5950:f32=0.0;
let mut t5951:f32=0.0;
let mut t5952:f32=0.0;
let mut t5953:f32=0.0;
let mut t5962:f32=0.0;
let mut t5963:f32=0.0;
let mut c5964:u8=0;
let mut t5965:f32=0.0;
let mut t5966:f32=0.0;
let mut t5967:f32=0.0;
let mut t5968:f32=0.0;
let mut t5969:f32=0.0;
let mut t5970:f32=0.0;
let mut t5971:f32=0.0;
let mut t5972:f32=0.0;
let mut t5973:f32=0.0;
let mut t5974:f32=0.0;
let mut t5975:f32=0.0;
let mut t5976:f32=0.0;
let mut t5977:f32=0.0;
let mut t5978:f32=0.0;
let mut t5979:f32=0.0;
let mut t5980:f32=0.0;
let mut t5981:f32=0.0;
let mut t5982:f32=0.0;
let mut t5983:f32=0.0;
let mut t5984:f32=0.0;
let mut t5985:f32=0.0;
let mut t5986:f32=0.0;
let mut t5987:f32=0.0;
let mut c5988:u8=0;
let mut t5989:f32=0.0;
let mut t5990:f32=0.0;
let mut t5991:f32=0.0;
let mut t5992:f32=0.0;
let mut t5993:f32=0.0;
let mut t5994:f32=0.0;
let mut t5995:f32=0.0;
let mut t5996:f32=0.0;
let mut t5997:f32=0.0;
let mut t5998:f32=0.0;
let mut t5999:f32=0.0;
let mut t6000:f32=0.0;
let mut t6001:f32=0.0;
let mut t6002:f32=0.0;
let mut t6003:f32=0.0;
let mut t6004:f32=0.0;
let mut t6005:f32=0.0;
let mut t6006:f32=0.0;
let mut t6007:f32=0.0;
let mut t6008:f32=0.0;
let mut t6009:f32=0.0;
let mut t6010:f32=0.0;
let mut t6011:f32=0.0;
let mut c6012:u8=0;
let mut t6013:f32=0.0;
let mut t6014:f32=0.0;
let mut t6015:f32=0.0;
let mut t6016:f32=0.0;
let mut t6017:f32=0.0;
let mut t6018:f32=0.0;
let mut t6019:f32=0.0;
let mut t6020:f32=0.0;
let mut t6021:f32=0.0;
let mut t6022:f32=0.0;
let mut t6023:f32=0.0;
let mut t6024:f32=0.0;
let mut t6025:f32=0.0;
let mut t6026:f32=0.0;
let mut t6027:f32=0.0;
let mut t6028:f32=0.0;
let mut t6029:f32=0.0;
let mut t6030:f32=0.0;
let mut t6031:f32=0.0;
let mut t6032:f32=0.0;
let mut t6033:f32=0.0;
let mut t6034:f32=0.0;
let mut t6035:f32=0.0;
let mut t6036:f32=0.0;
let mut t6037:f32=0.0;
let mut t6107:f32=0.0;
let mut t6108:f32=0.0;
let mut c6109:u8=0;
let mut t6110:f32=0.0;
let mut t6111:f32=0.0;
let mut t6112:f32=0.0;
let mut t6113:f32=0.0;
let mut t6114:f32=0.0;
let mut t6115:f32=0.0;
let mut t6116:f32=0.0;
let mut t6117:f32=0.0;
let mut t6118:f32=0.0;
let mut t6119:f32=0.0;
let mut t6120:f32=0.0;
let mut t6121:f32=0.0;
let mut t6122:f32=0.0;
let mut t6123:f32=0.0;
let mut t6124:f32=0.0;
let mut t6125:f32=0.0;
let mut t6126:f32=0.0;
let mut t6127:f32=0.0;
let mut t6128:f32=0.0;
let mut t6129:f32=0.0;
let mut t6130:f32=0.0;
let mut t6131:f32=0.0;
let mut t6132:f32=0.0;
let mut c6133:u8=0;
let mut t6134:f32=0.0;
let mut t6135:f32=0.0;
let mut t6136:f32=0.0;
let mut t6137:f32=0.0;
let mut t6138:f32=0.0;
let mut t6139:f32=0.0;
let mut t6140:f32=0.0;
let mut t6141:f32=0.0;
let mut t6142:f32=0.0;
let mut t6143:f32=0.0;
let mut t6144:f32=0.0;
let mut t6145:f32=0.0;
let mut t6146:f32=0.0;
let mut t6147:f32=0.0;
let mut t6148:f32=0.0;
let mut t6149:f32=0.0;
let mut t6150:f32=0.0;
let mut t6151:f32=0.0;
let mut t6152:f32=0.0;
let mut t6153:f32=0.0;
let mut t6154:f32=0.0;
let mut t6155:f32=0.0;
let mut t6156:f32=0.0;
let mut c6157:u8=0;
let mut t6158:f32=0.0;
let mut t6159:f32=0.0;
let mut t6160:f32=0.0;
let mut t6161:f32=0.0;
let mut t6162:f32=0.0;
let mut t6163:f32=0.0;
let mut t6164:f32=0.0;
let mut t6165:f32=0.0;
let mut t6166:f32=0.0;
let mut t6167:f32=0.0;
let mut t6168:f32=0.0;
let mut t6169:f32=0.0;
let mut t6170:f32=0.0;
let mut t6171:f32=0.0;
let mut t6172:f32=0.0;
let mut t6173:f32=0.0;
let mut t6174:f32=0.0;
let mut t6175:f32=0.0;
let mut t6176:f32=0.0;
let mut t6177:f32=0.0;
let mut t6178:f32=0.0;
let mut t6179:f32=0.0;
let mut t6180:f32=0.0;
let mut t6181:f32=0.0;
let mut t6182:f32=0.0;
let mut t6252:f32=0.0;
let mut t6253:f32=0.0;
let mut c6254:u8=0;
let mut t6255:f32=0.0;
let mut t6256:f32=0.0;
let mut t6257:f32=0.0;
let mut t6258:f32=0.0;
let mut t6259:f32=0.0;
let mut t6260:f32=0.0;
let mut t6261:f32=0.0;
let mut t6262:f32=0.0;
let mut t6263:f32=0.0;
let mut t6264:f32=0.0;
let mut t6265:f32=0.0;
let mut t6266:f32=0.0;
let mut t6267:f32=0.0;
let mut t6268:f32=0.0;
let mut t6269:f32=0.0;
let mut t6270:f32=0.0;
let mut t6271:f32=0.0;
let mut t6272:f32=0.0;
let mut t6273:f32=0.0;
let mut t6274:f32=0.0;
let mut t6275:f32=0.0;
let mut t6276:f32=0.0;
let mut t6277:f32=0.0;
let mut c6278:u8=0;
let mut t6279:f32=0.0;
let mut t6280:f32=0.0;
let mut t6281:f32=0.0;
let mut t6282:f32=0.0;
let mut t6283:f32=0.0;
let mut t6284:f32=0.0;
let mut t6285:f32=0.0;
let mut t6286:f32=0.0;
let mut t6287:f32=0.0;
let mut t6288:f32=0.0;
let mut t6289:f32=0.0;
let mut t6290:f32=0.0;
let mut t6291:f32=0.0;
let mut t6292:f32=0.0;
let mut t6293:f32=0.0;
let mut t6294:f32=0.0;
let mut t6295:f32=0.0;
let mut t6296:f32=0.0;
let mut t6297:f32=0.0;
let mut t6298:f32=0.0;
let mut t6299:f32=0.0;
let mut t6300:f32=0.0;
let mut t6301:f32=0.0;
let mut c6302:u8=0;
let mut t6303:f32=0.0;
let mut t6304:f32=0.0;
let mut t6305:f32=0.0;
let mut t6306:f32=0.0;
let mut t6307:f32=0.0;
let mut t6308:f32=0.0;
let mut t6309:f32=0.0;
let mut t6310:f32=0.0;
let mut t6311:f32=0.0;
let mut t6312:f32=0.0;
let mut t6313:f32=0.0;
let mut t6314:f32=0.0;
let mut t6315:f32=0.0;
let mut t6316:f32=0.0;
let mut t6317:f32=0.0;
let mut t6318:f32=0.0;
let mut t6319:f32=0.0;
let mut t6320:f32=0.0;
let mut t6321:f32=0.0;
let mut t6322:f32=0.0;
let mut t6323:f32=0.0;
let mut t6324:f32=0.0;
let mut t6325:f32=0.0;
let mut t6326:f32=0.0;
let mut t6327:f32=0.0;
let mut t6397:f32=0.0;
let mut t6398:f32=0.0;
let mut c6399:u8=0;
let mut t6400:f32=0.0;
let mut t6401:f32=0.0;
let mut t6402:f32=0.0;
let mut t6403:f32=0.0;
let mut t6404:f32=0.0;
let mut t6405:f32=0.0;
let mut t6406:f32=0.0;
let mut t6407:f32=0.0;
let mut t6408:f32=0.0;
let mut t6409:f32=0.0;
let mut t6410:f32=0.0;
let mut t6411:f32=0.0;
let mut t6412:f32=0.0;
let mut t6413:f32=0.0;
let mut t6414:f32=0.0;
let mut t6415:f32=0.0;
let mut t6416:f32=0.0;
let mut t6417:f32=0.0;
let mut t6418:f32=0.0;
let mut t6419:f32=0.0;
let mut t6420:f32=0.0;
let mut t6421:f32=0.0;
let mut t6422:f32=0.0;
let mut c6423:u8=0;
let mut t6424:f32=0.0;
let mut t6425:f32=0.0;
let mut t6426:f32=0.0;
let mut t6427:f32=0.0;
let mut t6428:f32=0.0;
let mut t6429:f32=0.0;
let mut t6430:f32=0.0;
let mut t6431:f32=0.0;
let mut t6432:f32=0.0;
let mut t6433:f32=0.0;
let mut t6434:f32=0.0;
let mut t6435:f32=0.0;
let mut t6436:f32=0.0;
let mut t6437:f32=0.0;
let mut t6438:f32=0.0;
let mut t6439:f32=0.0;
let mut t6440:f32=0.0;
let mut t6441:f32=0.0;
let mut t6442:f32=0.0;
let mut t6443:f32=0.0;
let mut t6444:f32=0.0;
let mut t6445:f32=0.0;
let mut t6446:f32=0.0;
let mut c6447:u8=0;
let mut t6448:f32=0.0;
let mut t6449:f32=0.0;
let mut t6450:f32=0.0;
let mut t6451:f32=0.0;
let mut t6452:f32=0.0;
let mut t6453:f32=0.0;
let mut t6454:f32=0.0;
let mut t6455:f32=0.0;
let mut t6456:f32=0.0;
let mut t6457:f32=0.0;
let mut t6458:f32=0.0;
let mut t6459:f32=0.0;
let mut t6460:f32=0.0;
let mut t6461:f32=0.0;
let mut t6462:f32=0.0;
let mut t6463:f32=0.0;
let mut t6464:f32=0.0;
let mut t6465:f32=0.0;
let mut t6466:f32=0.0;
let mut t6467:f32=0.0;
let mut t6468:f32=0.0;
let mut t6469:f32=0.0;
let mut t6470:f32=0.0;
let mut t6471:f32=0.0;
let mut t6472:f32=0.0;
t4612 = terrain.height(origin[0], origin[2]);
t4613 = (axis[0] * 1.0_f32);
t4614 = (axis[1] * 0.0_f32);
t4615 = (0.0_f32 * axis[0]);
t4616 = (0.0_f32 * axis[1]);
t4617 = (t4614 - t4613);
t4618 = (axis[2] * 1.0_f32);
t4619 = (axis[2] * 0.0_f32);
t4620 = (t4618 - t4616);
t4621 = (t4615 - t4619);
t4622 = (t4620 * t4620);
t4623 = (t4621 * t4621);
t4624 = (t4623 + t4622);
t4625 = (t4617 * t4617);
t4626 = (t4624 + t4625);
t4627 = sqrt(t4626);
t4628 = (t4627 + 0.0010000000474974513_f32);
t4629 = (t4620 / t4628);
t4630 = (t4621 / t4628);
t4631 = (t4617 / t4628);
t4632 = (t4630 * axis[0]);
t4633 = (t4629 * axis[1]);
t4634 = (t4629 * axis[2]);
t4635 = (t4630 * axis[2]);
t4636 = (t4632 - t4633);
t4637 = (t4631 * axis[1]);
t4638 = (t4631 * axis[0]);
t4639 = (t4637 - t4635);
t4640 = (t4634 - t4638);
t4641 = (axis[0] * 2.0_f32);
t4643 = (axis[2] * 2.0_f32);
t4644 = (t4629 + origin[0]);
t4646 = (t4631 + origin[2]);
t4647 = (t4644 - t4641);
t4649 = (t4646 - t4643);
t4650 = (axis[0] * 2.0_f32);
t4652 = (axis[2] * 2.0_f32);
t4653 = (origin[0] - t4629);
t4655 = (origin[2] - t4631);
t4656 = (t4653 - t4650);
t4658 = (t4655 - t4652);
t4659 = (axis[0] * 5.0_f32);
t4661 = (axis[2] * 5.0_f32);
t4662 = (t4629 + origin[0]);
t4664 = (t4631 + origin[2]);
t4665 = (t4662 - t4659);
t4667 = (t4664 - t4661);
t4668 = (axis[0] * 5.0_f32);
t4670 = (axis[2] * 5.0_f32);
t4671 = (origin[0] - t4629);
t4673 = (origin[2] - t4631);
t4674 = (t4671 - t4668);
t4676 = (t4673 - t4670);
t4677 = terrain.height(t4647, t4649);
t4678 = (t4647 - 0.0_f32);
t4679 = (t4677 - 0.0_f32);
t4680 = (t4649 - 0.0_f32);
t4681 = (0.0_f32 * t4678);
t4682 = (0.0_f32 * t4679);
t4683 = (t4682 + t4681);
t4684 = (0.0_f32 * t4680);
t4685 = (t4683 + t4684);
t4686 = !((t4685 > 9.999999747378752e-05_f32));
if t4686 {
} else {
}
t4707 = terrain.height(t4656, t4658);
t4708 = (t4656 - 0.0_f32);
t4709 = (t4707 - 0.0_f32);
t4710 = (t4658 - 0.0_f32);
t4711 = (0.0_f32 * t4708);
t4712 = (0.0_f32 * t4709);
t4713 = (t4712 + t4711);
t4714 = (0.0_f32 * t4710);
t4715 = (t4713 + t4714);
t4716 = !((t4715 > 9.999999747378752e-05_f32));
if t4716 {
} else {
}
t4737 = terrain.height(t4665, t4667);
t4738 = (t4665 - 0.0_f32);
t4739 = (t4737 - 0.0_f32);
t4740 = (t4667 - 0.0_f32);
t4741 = (0.0_f32 * t4738);
t4742 = (0.0_f32 * t4739);
t4743 = (t4742 + t4741);
t4744 = (0.0_f32 * t4740);
t4745 = (t4743 + t4744);
t4746 = !((t4745 > 9.999999747378752e-05_f32));
if t4746 {
} else {
}
t4767 = terrain.height(t4674, t4676);
t4768 = (t4674 - 0.0_f32);
t4769 = (t4767 - 0.0_f32);
t4770 = (t4676 - 0.0_f32);
t4771 = (0.0_f32 * t4768);
t4772 = (0.0_f32 * t4769);
t4773 = (t4772 + t4771);
t4774 = (0.0_f32 * t4770);
t4775 = (t4773 + t4774);
t4776 = !((t4775 > 9.999999747378752e-05_f32));
if t4776 {
} else {
}
t4797 = (t4639 * 2.5_f32);
t4798 = (t4640 * 2.5_f32);
t4799 = (t4636 * 2.5_f32);
t4800 = (axis[0] * 5.0_f32);
t4801 = (axis[1] * 5.0_f32);
t4802 = (axis[2] * 5.0_f32);
t4803 = (t4800 - t4797);
t4804 = (t4801 - t4798);
t4805 = (t4802 - t4799);
t4806 = (t4639 * 0.5_f32);
t4807 = (t4640 * 0.5_f32);
t4808 = (t4636 * 0.5_f32);
t4809 = (t4629 * 0.20000000298023224_f32);
t4810 = (t4630 * 0.20000000298023224_f32);
t4811 = (t4631 * 0.20000000298023224_f32);
t4812 = (t4639 * 4.0_f32);
t4813 = (t4640 * 4.0_f32);
t4814 = (t4636 * 4.0_f32);
t4815 = (t4629 * 7.800000190734863_f32);
t4816 = (t4630 * 7.800000190734863_f32);
t4817 = (t4631 * 7.800000190734863_f32);
t4818 = (t4815 + origin[0]);
t4819 = (t4816 + t4612);
t4820 = (t4817 + origin[2]);
t4821 = (t4812 + t4818);
t4822 = (t4813 + t4819);
t4823 = (t4814 + t4820);
out.push(Primitive{kind,shape:"box".into(),color:180,points:vec![[t4821, t4822, t4823], [t4809, t4810, t4811], [t4806, t4807, t4808], [t4803, t4804, t4805]]});
t4824 = (t4639 * 2.5_f32);
t4825 = (t4640 * 2.5_f32);
t4826 = (t4636 * 2.5_f32);
t4827 = (axis[0] * 5.0_f32);
t4828 = (axis[1] * 5.0_f32);
t4829 = (axis[2] * 5.0_f32);
t4830 = (t4827 - t4824);
t4831 = (t4828 - t4825);
t4832 = (t4829 - t4826);
t4833 = (t4639 * 0.5_f32);
t4834 = (t4640 * 0.5_f32);
t4835 = (t4636 * 0.5_f32);
t4836 = (t4629 * 0.20000000298023224_f32);
t4837 = (t4630 * 0.20000000298023224_f32);
t4838 = (t4631 * 0.20000000298023224_f32);
t4839 = (t4639 * 4.0_f32);
t4840 = (t4640 * 4.0_f32);
t4841 = (t4636 * 4.0_f32);
t4842 = (t4629 * 7.800000190734863_f32);
t4843 = (t4630 * 7.800000190734863_f32);
t4844 = (t4631 * 7.800000190734863_f32);
t4845 = (origin[0] - t4842);
t4846 = (t4612 - t4843);
t4847 = (origin[2] - t4844);
t4848 = (t4839 + t4845);
t4849 = (t4840 + t4846);
t4850 = (t4841 + t4847);
out.push(Primitive{kind,shape:"box".into(),color:180,points:vec![[t4848, t4849, t4850], [t4836, t4837, t4838], [t4833, t4834, t4835], [t4830, t4831, t4832]]});
t4851 = (axis[0] * 0.20000000298023224_f32);
t4852 = (axis[1] * 0.20000000298023224_f32);
t4853 = (axis[2] * 0.20000000298023224_f32);
t4854 = (t4639 * 0.5_f32);
t4855 = (t4640 * 0.5_f32);
t4856 = (t4636 * 0.5_f32);
t4857 = (t4629 * 8.0_f32);
t4858 = (t4630 * 8.0_f32);
t4859 = (t4631 * 8.0_f32);
t4860 = (t4639 * 1.75_f32);
t4861 = (t4640 * 1.75_f32);
t4862 = (t4636 * 1.75_f32);
t4863 = (axis[0] * 4.800000190734863_f32);
t4864 = (axis[1] * 4.800000190734863_f32);
t4865 = (axis[2] * 4.800000190734863_f32);
t4866 = (t4863 + origin[0]);
t4867 = (t4864 + t4612);
t4868 = (t4865 + origin[2]);
t4869 = (t4860 + t4866);
t4870 = (t4861 + t4867);
t4871 = (t4862 + t4868);
out.push(Primitive{kind,shape:"box".into(),color:180,points:vec![[t4869, t4870, t4871], [t4857, t4858, t4859], [t4854, t4855, t4856], [t4851, t4852, t4853]]});
t4872 = (axis[0] * 0.20000000298023224_f32);
t4873 = (axis[1] * 0.20000000298023224_f32);
t4874 = (axis[2] * 0.20000000298023224_f32);
t4875 = (t4639 * 0.5_f32);
t4876 = (t4640 * 0.5_f32);
t4877 = (t4636 * 0.5_f32);
t4878 = (t4629 * 8.0_f32);
t4879 = (t4630 * 8.0_f32);
t4880 = (t4631 * 8.0_f32);
t4881 = (t4639 * 6.25_f32);
t4882 = (t4640 * 6.25_f32);
t4883 = (t4636 * 6.25_f32);
t4884 = (axis[0] * 4.800000190734863_f32);
t4885 = (axis[1] * 4.800000190734863_f32);
t4886 = (axis[2] * 4.800000190734863_f32);
t4887 = (origin[0] - t4884);
t4888 = (t4612 - t4885);
t4889 = (origin[2] - t4886);
t4890 = (t4881 + t4887);
t4891 = (t4882 + t4888);
t4892 = (t4883 + t4889);
out.push(Primitive{kind,shape:"box".into(),color:180,points:vec![[t4890, t4891, t4892], [t4878, t4879, t4880], [t4875, t4876, t4877], [t4872, t4873, t4874]]});
t4893 = (t4612 + 1.25_f32);
t4894 = (t4893 * 0.5_f32);
t4895 = (axis[0] * 0.5_f32);
t4896 = (axis[1] * 0.5_f32);
t4897 = (axis[2] * 0.5_f32);
t4898 = (t4639 * t4894);
t4899 = (t4640 * t4894);
t4900 = (t4636 * t4894);
t4901 = (t4629 * 8.0_f32);
t4902 = (t4630 * 8.0_f32);
t4903 = (t4631 * 8.0_f32);
t4904 = (axis[0] * 4.5_f32);
t4905 = (axis[1] * 4.5_f32);
t4906 = (axis[2] * 4.5_f32);
t4907 = (t4904 + origin[0]);
t4908 = (t4905 + t4894);
t4909 = (t4906 + origin[2]);
out.push(Primitive{kind,shape:"box".into(),color:144,points:vec![[t4907, t4908, t4909], [t4901, t4902, t4903], [t4898, t4899, t4900], [t4895, t4896, t4897]]});
t4910 = (t4612 + 1.0_f32);
t4911 = (t4910 + 0.75_f32);
t4912 = (t4911 * 0.5_f32);
t4913 = (axis[0] * 0.5_f32);
t4914 = (axis[1] * 0.5_f32);
t4915 = (axis[2] * 0.5_f32);
t4916 = (t4639 * t4912);
t4917 = (t4640 * t4912);
t4918 = (t4636 * t4912);
t4919 = (t4629 * 8.0_f32);
t4920 = (t4630 * 8.0_f32);
t4921 = (t4631 * 8.0_f32);
t4922 = (axis[0] * 3.5_f32);
t4923 = (axis[1] * 3.5_f32);
t4924 = (axis[2] * 3.5_f32);
t4925 = (t4922 + origin[0]);
t4926 = (t4923 + t4912);
t4927 = (t4924 + origin[2]);
out.push(Primitive{kind,shape:"box".into(),color:144,points:vec![[t4925, t4926, t4927], [t4919, t4920, t4921], [t4916, t4917, t4918], [t4913, t4914, t4915]]});
rng.cursor = rng.cursor.wrapping_add(1);
t4928 = rng.table[usize::from(rng.cursor.wrapping_add(0))];
t4929 = (t4928 * 0.800000011920929_f32);
t4930 = (t4929 - 7.300000190734863_f32);
t4931 = (t4912 * 2.0_f32);
t4932 = (t4931 + 0.949999988079071_f32);
t4933 = (t4931 + 0.4000000059604645_f32);
t4934 = (t4931 - 0.20000000298023224_f32);
t4935 = t4930;
while (7.5_f32 > t4935) {
rng.cursor = rng.cursor.wrapping_add(1);
t4936 = rng.table[usize::from(rng.cursor.wrapping_add(0))];
t4937 = (t4936 * 11.0_f32);
c4938 = (t4937 as u8).wrapping_shl(2).wrapping_sub(108);
t4939 = (axis[0] * 0.15000000596046448_f32);
t4940 = (axis[1] * 0.15000000596046448_f32);
t4941 = (axis[2] * 0.15000000596046448_f32);
t4942 = (t4639 * 0.15000000596046448_f32);
t4943 = (t4640 * 0.15000000596046448_f32);
t4944 = (t4636 * 0.15000000596046448_f32);
t4945 = (t4629 * 0.15000000596046448_f32);
t4946 = (t4630 * 0.15000000596046448_f32);
t4947 = (t4631 * 0.15000000596046448_f32);
t4948 = (t4629 * t4935);
t4949 = (t4630 * t4935);
t4950 = (t4631 * t4935);
t4951 = (axis[0] * 3.8000001907348633_f32);
t4952 = (axis[1] * 3.8000001907348633_f32);
t4953 = (axis[2] * 3.8000001907348633_f32);
t4954 = (t4951 + origin[0]);
t4955 = (t4952 + t4932);
t4956 = (t4953 + origin[2]);
t4957 = (t4948 + t4954);
t4958 = (t4949 + t4955);
t4959 = (t4950 + t4956);
out.push(Primitive{kind,shape:"box".into(),color:c4938 as u32,points:vec![[t4957, t4958, t4959], [t4945, t4946, t4947], [t4942, t4943, t4944], [t4939, t4940, t4941]]});
rng.cursor = rng.cursor.wrapping_add(1);
t4960 = rng.table[usize::from(rng.cursor.wrapping_add(0))];
t4961 = (t4960 * 11.0_f32);
c4962 = (t4961 as u8).wrapping_shl(2).wrapping_sub(108);
t4963 = (axis[0] * 0.20000000298023224_f32);
t4964 = (axis[1] * 0.20000000298023224_f32);
t4965 = (axis[2] * 0.20000000298023224_f32);
t4966 = (t4639 * 0.4000000059604645_f32);
t4967 = (t4640 * 0.4000000059604645_f32);
t4968 = (t4636 * 0.4000000059604645_f32);
t4969 = (t4629 * 0.30000001192092896_f32);
t4970 = (t4630 * 0.30000001192092896_f32);
t4971 = (t4631 * 0.30000001192092896_f32);
t4972 = (t4629 * t4935);
t4973 = (t4630 * t4935);
t4974 = (t4631 * t4935);
t4975 = (axis[0] * 3.6999998092651367_f32);
t4976 = (axis[1] * 3.6999998092651367_f32);
t4977 = (axis[2] * 3.6999998092651367_f32);
t4978 = (t4975 + origin[0]);
t4979 = (t4976 + t4933);
t4980 = (t4977 + origin[2]);
t4981 = (t4972 + t4978);
t4982 = (t4973 + t4979);
t4983 = (t4974 + t4980);
out.push(Primitive{kind,shape:"box".into(),color:c4962 as u32,points:vec![[t4981, t4982, t4983], [t4969, t4970, t4971], [t4966, t4967, t4968], [t4963, t4964, t4965]]});
rng.cursor = rng.cursor.wrapping_add(1);
t4984 = rng.table[usize::from(rng.cursor.wrapping_add(0))];
t4985 = (t4984 * 11.0_f32);
c4986 = (t4985 as u8).wrapping_shl(2).wrapping_sub(108);
t4987 = (axis[0] * 0.4000000059604645_f32);
t4988 = (axis[1] * 0.4000000059604645_f32);
t4989 = (axis[2] * 0.4000000059604645_f32);
t4990 = (t4639 * 0.30000001192092896_f32);
t4991 = (t4640 * 0.30000001192092896_f32);
t4992 = (t4636 * 0.30000001192092896_f32);
t4993 = (t4629 * 0.5_f32);
t4994 = (t4630 * 0.5_f32);
t4995 = (t4631 * 0.5_f32);
t4996 = (t4629 * t4935);
t4997 = (t4630 * t4935);
t4998 = (t4631 * t4935);
t4999 = (axis[0] * 3.9000000953674316_f32);
t5000 = (axis[1] * 3.9000000953674316_f32);
t5001 = (axis[2] * 3.9000000953674316_f32);
t5002 = (t4999 + origin[0]);
t5003 = (t5000 + t4934);
t5004 = (t5001 + origin[2]);
t5005 = (t4996 + t5002);
t5006 = (t4997 + t5003);
t5007 = (t4998 + t5004);
out.push(Primitive{kind,shape:"box".into(),color:c4986 as u32,points:vec![[t5005, t5006, t5007], [t4993, t4994, t4995], [t4990, t4991, t4992], [t4987, t4988, t4989]]});
rng.cursor = rng.cursor.wrapping_add(1);
t5008 = rng.table[usize::from(rng.cursor.wrapping_add(0))];
t5009 = (t5008 * 0.800000011920929_f32);
t5010 = (t5009 + 0.800000011920929_f32);
t5011 = (t5010 + t4935);
t4935 = t5011;
}
t5012 = (t4612 + 1.0_f32);
t5013 = (t5012 + 1.25_f32);
t5014 = (t5013 * 0.5_f32);
t5015 = (axis[0] * 0.5_f32);
t5016 = (axis[1] * 0.5_f32);
t5017 = (axis[2] * 0.5_f32);
t5018 = (t4639 * t5014);
t5019 = (t4640 * t5014);
t5020 = (t4636 * t5014);
t5021 = (t4629 * 8.0_f32);
t5022 = (t4630 * 8.0_f32);
t5023 = (t4631 * 8.0_f32);
t5024 = (axis[0] * 2.5_f32);
t5025 = (axis[1] * 2.5_f32);
t5026 = (axis[2] * 2.5_f32);
t5027 = (t5024 + origin[0]);
t5028 = (t5025 + t5014);
t5029 = (t5026 + origin[2]);
out.push(Primitive{kind,shape:"box".into(),color:144,points:vec![[t5027, t5028, t5029], [t5021, t5022, t5023], [t5018, t5019, t5020], [t5015, t5016, t5017]]});
rng.cursor = rng.cursor.wrapping_add(1);
t5030 = rng.table[usize::from(rng.cursor.wrapping_add(0))];
t5031 = (t5030 * 0.800000011920929_f32);
t5032 = (t5031 - 7.300000190734863_f32);
t5033 = (t5014 * 2.0_f32);
t5034 = (t5033 + 0.949999988079071_f32);
t5035 = (t5033 + 0.4000000059604645_f32);
t5036 = (t5033 - 0.20000000298023224_f32);
t5037 = t5032;
while (7.5_f32 > t5037) {
rng.cursor = rng.cursor.wrapping_add(1);
t5038 = rng.table[usize::from(rng.cursor.wrapping_add(0))];
t5039 = (t5038 * 11.0_f32);
c5040 = (t5039 as u8).wrapping_shl(2).wrapping_sub(108);
t5041 = (axis[0] * 0.15000000596046448_f32);
t5042 = (axis[1] * 0.15000000596046448_f32);
t5043 = (axis[2] * 0.15000000596046448_f32);
t5044 = (t4639 * 0.15000000596046448_f32);
t5045 = (t4640 * 0.15000000596046448_f32);
t5046 = (t4636 * 0.15000000596046448_f32);
t5047 = (t4629 * 0.15000000596046448_f32);
t5048 = (t4630 * 0.15000000596046448_f32);
t5049 = (t4631 * 0.15000000596046448_f32);
t5050 = (t4629 * t5037);
t5051 = (t4630 * t5037);
t5052 = (t4631 * t5037);
t5053 = (axis[0] * 2.8000001907348633_f32);
t5054 = (axis[1] * 2.8000001907348633_f32);
t5055 = (axis[2] * 2.8000001907348633_f32);
t5056 = (t5053 + origin[0]);
t5057 = (t5054 + t5034);
t5058 = (t5055 + origin[2]);
t5059 = (t5050 + t5056);
t5060 = (t5051 + t5057);
t5061 = (t5052 + t5058);
out.push(Primitive{kind,shape:"box".into(),color:c5040 as u32,points:vec![[t5059, t5060, t5061], [t5047, t5048, t5049], [t5044, t5045, t5046], [t5041, t5042, t5043]]});
rng.cursor = rng.cursor.wrapping_add(1);
t5062 = rng.table[usize::from(rng.cursor.wrapping_add(0))];
t5063 = (t5062 * 11.0_f32);
c5064 = (t5063 as u8).wrapping_shl(2).wrapping_sub(108);
t5065 = (axis[0] * 0.20000000298023224_f32);
t5066 = (axis[1] * 0.20000000298023224_f32);
t5067 = (axis[2] * 0.20000000298023224_f32);
t5068 = (t4639 * 0.4000000059604645_f32);
t5069 = (t4640 * 0.4000000059604645_f32);
t5070 = (t4636 * 0.4000000059604645_f32);
t5071 = (t4629 * 0.30000001192092896_f32);
t5072 = (t4630 * 0.30000001192092896_f32);
t5073 = (t4631 * 0.30000001192092896_f32);
t5074 = (t4629 * t5037);
t5075 = (t4630 * t5037);
t5076 = (t4631 * t5037);
t5077 = (axis[0] * 2.6999998092651367_f32);
t5078 = (axis[1] * 2.6999998092651367_f32);
t5079 = (axis[2] * 2.6999998092651367_f32);
t5080 = (t5077 + origin[0]);
t5081 = (t5078 + t5035);
t5082 = (t5079 + origin[2]);
t5083 = (t5074 + t5080);
t5084 = (t5075 + t5081);
t5085 = (t5076 + t5082);
out.push(Primitive{kind,shape:"box".into(),color:c5064 as u32,points:vec![[t5083, t5084, t5085], [t5071, t5072, t5073], [t5068, t5069, t5070], [t5065, t5066, t5067]]});
rng.cursor = rng.cursor.wrapping_add(1);
t5086 = rng.table[usize::from(rng.cursor.wrapping_add(0))];
t5087 = (t5086 * 11.0_f32);
c5088 = (t5087 as u8).wrapping_shl(2).wrapping_sub(108);
t5089 = (axis[0] * 0.4000000059604645_f32);
t5090 = (axis[1] * 0.4000000059604645_f32);
t5091 = (axis[2] * 0.4000000059604645_f32);
t5092 = (t4639 * 0.30000001192092896_f32);
t5093 = (t4640 * 0.30000001192092896_f32);
t5094 = (t4636 * 0.30000001192092896_f32);
t5095 = (t4629 * 0.5_f32);
t5096 = (t4630 * 0.5_f32);
t5097 = (t4631 * 0.5_f32);
t5098 = (t4629 * t5037);
t5099 = (t4630 * t5037);
t5100 = (t4631 * t5037);
t5101 = (axis[0] * 2.9000000953674316_f32);
t5102 = (axis[1] * 2.9000000953674316_f32);
t5103 = (axis[2] * 2.9000000953674316_f32);
t5104 = (t5101 + origin[0]);
t5105 = (t5102 + t5036);
t5106 = (t5103 + origin[2]);
t5107 = (t5098 + t5104);
t5108 = (t5099 + t5105);
t5109 = (t5100 + t5106);
out.push(Primitive{kind,shape:"box".into(),color:c5088 as u32,points:vec![[t5107, t5108, t5109], [t5095, t5096, t5097], [t5092, t5093, t5094], [t5089, t5090, t5091]]});
rng.cursor = rng.cursor.wrapping_add(1);
t5110 = rng.table[usize::from(rng.cursor.wrapping_add(0))];
t5111 = (t5110 * 0.800000011920929_f32);
t5112 = (t5111 + 0.800000011920929_f32);
t5113 = (t5112 + t5037);
t5037 = t5113;
}
t5114 = (t4612 + 3.5_f32);
t5115 = (t4612 + 1.0_f32);
t5116 = (t5114 - 1.75_f32);
t5117 = (t5115 + 1.75_f32);
t5118 = (t5116 * 0.5_f32);
t5119 = (t5117 * 0.5_f32);
t5120 = (axis[0] * 0.5_f32);
t5121 = (axis[1] * 0.5_f32);
t5122 = (axis[2] * 0.5_f32);
t5123 = (t4639 * t5119);
t5124 = (t4640 * t5119);
t5125 = (t4636 * t5119);
t5126 = (t4629 * 3.5_f32);
t5127 = (t4630 * 3.5_f32);
t5128 = (t4631 * 3.5_f32);
t5129 = (t4629 * 4.5_f32);
t5130 = (t4630 * 4.5_f32);
t5131 = (t4631 * 4.5_f32);
t5132 = (axis[0] * 1.5_f32);
t5133 = (axis[1] * 1.5_f32);
t5134 = (axis[2] * 1.5_f32);
t5135 = (t5132 + origin[0]);
t5136 = (t5133 + t5119);
t5137 = (t5134 + origin[2]);
t5138 = (t5129 + t5135);
t5139 = (t5130 + t5136);
t5140 = (t5131 + t5137);
out.push(Primitive{kind,shape:"box".into(),color:144,points:vec![[t5138, t5139, t5140], [t5126, t5127, t5128], [t5123, t5124, t5125], [t5120, t5121, t5122]]});
t5141 = (axis[0] * 0.5_f32);
t5142 = (axis[1] * 0.5_f32);
t5143 = (axis[2] * 0.5_f32);
t5144 = (t4639 * t5119);
t5145 = (t4640 * t5119);
t5146 = (t4636 * t5119);
t5147 = (t4629 * 3.5_f32);
t5148 = (t4630 * 3.5_f32);
t5149 = (t4631 * 3.5_f32);
t5150 = (t4629 * 4.5_f32);
t5151 = (t4630 * 4.5_f32);
t5152 = (t4631 * 4.5_f32);
t5153 = (axis[0] * 1.5_f32);
t5154 = (axis[1] * 1.5_f32);
t5155 = (axis[2] * 1.5_f32);
t5156 = (t5153 + origin[0]);
t5157 = (t5154 + t5119);
t5158 = (t5155 + origin[2]);
t5159 = (t5156 - t5150);
t5160 = (t5157 - t5151);
t5161 = (t5158 - t5152);
out.push(Primitive{kind,shape:"box".into(),color:144,points:vec![[t5159, t5160, t5161], [t5147, t5148, t5149], [t5144, t5145, t5146], [t5141, t5142, t5143]]});
t5162 = (axis[0] * 0.5_f32);
t5163 = (axis[1] * 0.5_f32);
t5164 = (axis[2] * 0.5_f32);
t5165 = (t4639 * t5118);
t5166 = (t4640 * t5118);
t5167 = (t4636 * t5118);
t5168 = (t4629 * 1.0_f32);
t5169 = (t4630 * 1.0_f32);
t5170 = (t4631 * 1.0_f32);
t5171 = (axis[0] * 1.5_f32);
t5172 = (axis[1] * 1.5_f32);
t5173 = (axis[2] * 1.5_f32);
t5174 = (t5171 + origin[0]);
t5175 = (t5172 + t5118);
t5176 = (t5173 + origin[2]);
out.push(Primitive{kind,shape:"box".into(),color:144,points:vec![[t5174, t5175, t5176], [t5168, t5169, t5170], [t5165, t5166, t5167], [t5162, t5163, t5164]]});
t5177 = rng.table[usize::from(rng.cursor.wrapping_add(1))];
t5178 = (t5177 * 0.800000011920929_f32);
t5179 = (t5178 - 7.300000190734863_f32);
t5180 = (t5119 * 2.0_f32);
t5181 = (t5180 + 0.949999988079071_f32);
t5182 = (t5180 + 0.4000000059604645_f32);
t5183 = (t5180 - 0.20000000298023224_f32);
t5184 = t5179;
while (-1.5_f32 > t5184) {
rng.cursor = rng.cursor.wrapping_add(2);
t5185 = rng.table[usize::from(rng.cursor.wrapping_add(0))];
t5186 = (t5185 * 11.0_f32);
c5187 = (t5186 as u8).wrapping_shl(2).wrapping_sub(108);
t5188 = (axis[0] * 0.15000000596046448_f32);
t5189 = (axis[1] * 0.15000000596046448_f32);
t5190 = (axis[2] * 0.15000000596046448_f32);
t5191 = (t4639 * 0.15000000596046448_f32);
t5192 = (t4640 * 0.15000000596046448_f32);
t5193 = (t4636 * 0.15000000596046448_f32);
t5194 = (t4629 * 0.15000000596046448_f32);
t5195 = (t4630 * 0.15000000596046448_f32);
t5196 = (t4631 * 0.15000000596046448_f32);
t5197 = (t4629 * t5184);
t5198 = (t4630 * t5184);
t5199 = (t4631 * t5184);
t5200 = (axis[0] * 1.8000001907348633_f32);
t5201 = (axis[1] * 1.8000001907348633_f32);
t5202 = (axis[2] * 1.8000001907348633_f32);
t5203 = (t5200 + origin[0]);
t5204 = (t5201 + t5181);
t5205 = (t5202 + origin[2]);
t5206 = (t5197 + t5203);
t5207 = (t5198 + t5204);
t5208 = (t5199 + t5205);
out.push(Primitive{kind,shape:"box".into(),color:c5187 as u32,points:vec![[t5206, t5207, t5208], [t5194, t5195, t5196], [t5191, t5192, t5193], [t5188, t5189, t5190]]});
rng.cursor = rng.cursor.wrapping_add(1);
t5209 = rng.table[usize::from(rng.cursor.wrapping_add(0))];
t5210 = (t5209 * 11.0_f32);
c5211 = (t5210 as u8).wrapping_shl(2).wrapping_sub(108);
t5212 = (axis[0] * 0.20000000298023224_f32);
t5213 = (axis[1] * 0.20000000298023224_f32);
t5214 = (axis[2] * 0.20000000298023224_f32);
t5215 = (t4639 * 0.4000000059604645_f32);
t5216 = (t4640 * 0.4000000059604645_f32);
t5217 = (t4636 * 0.4000000059604645_f32);
t5218 = (t4629 * 0.30000001192092896_f32);
t5219 = (t4630 * 0.30000001192092896_f32);
t5220 = (t4631 * 0.30000001192092896_f32);
t5221 = (t4629 * t5184);
t5222 = (t4630 * t5184);
t5223 = (t4631 * t5184);
t5224 = (axis[0] * 1.6999998092651367_f32);
t5225 = (axis[1] * 1.6999998092651367_f32);
t5226 = (axis[2] * 1.6999998092651367_f32);
t5227 = (t5224 + origin[0]);
t5228 = (t5225 + t5182);
t5229 = (t5226 + origin[2]);
t5230 = (t5221 + t5227);
t5231 = (t5222 + t5228);
t5232 = (t5223 + t5229);
out.push(Primitive{kind,shape:"box".into(),color:c5211 as u32,points:vec![[t5230, t5231, t5232], [t5218, t5219, t5220], [t5215, t5216, t5217], [t5212, t5213, t5214]]});
rng.cursor = rng.cursor.wrapping_add(1);
t5233 = rng.table[usize::from(rng.cursor.wrapping_add(0))];
t5234 = (t5233 * 11.0_f32);
c5235 = (t5234 as u8).wrapping_shl(2).wrapping_sub(108);
t5236 = (axis[0] * 0.4000000059604645_f32);
t5237 = (axis[1] * 0.4000000059604645_f32);
t5238 = (axis[2] * 0.4000000059604645_f32);
t5239 = (t4639 * 0.30000001192092896_f32);
t5240 = (t4640 * 0.30000001192092896_f32);
t5241 = (t4636 * 0.30000001192092896_f32);
t5242 = (t4629 * 0.5_f32);
t5243 = (t4630 * 0.5_f32);
t5244 = (t4631 * 0.5_f32);
t5245 = (t4629 * t5184);
t5246 = (t4630 * t5184);
t5247 = (t4631 * t5184);
t5248 = (axis[0] * 1.9000000953674316_f32);
t5249 = (axis[1] * 1.9000000953674316_f32);
t5250 = (axis[2] * 1.9000000953674316_f32);
t5251 = (t5248 + origin[0]);
t5252 = (t5249 + t5183);
t5253 = (t5250 + origin[2]);
t5254 = (t5245 + t5251);
t5255 = (t5246 + t5252);
t5256 = (t5247 + t5253);
out.push(Primitive{kind,shape:"box".into(),color:c5235 as u32,points:vec![[t5254, t5255, t5256], [t5242, t5243, t5244], [t5239, t5240, t5241], [t5236, t5237, t5238]]});
t5257 = rng.table[usize::from(rng.cursor.wrapping_add(1))];
t5258 = (t5257 * 0.800000011920929_f32);
t5259 = (t5258 + 0.800000011920929_f32);
t5260 = (t5259 + t5184);
t5184 = t5260;
}
rng.cursor = rng.cursor.wrapping_add(2);
t5261 = rng.table[usize::from(rng.cursor.wrapping_add(0))];
t5262 = (t5261 * 0.800000011920929_f32);
t5263 = (t5262 + 1.7000000476837158_f32);
t5264 = (t5119 * 2.0_f32);
t5265 = (t5264 + 0.949999988079071_f32);
t5266 = (t5264 + 0.4000000059604645_f32);
t5267 = (t5264 - 0.20000000298023224_f32);
t5268 = t5263;
while (7.5_f32 > t5268) {
rng.cursor = rng.cursor.wrapping_add(1);
t5269 = rng.table[usize::from(rng.cursor.wrapping_add(0))];
t5270 = (t5269 * 11.0_f32);
c5271 = (t5270 as u8).wrapping_shl(2).wrapping_sub(108);
t5272 = (axis[0] * 0.15000000596046448_f32);
t5273 = (axis[1] * 0.15000000596046448_f32);
t5274 = (axis[2] * 0.15000000596046448_f32);
t5275 = (t4639 * 0.15000000596046448_f32);
t5276 = (t4640 * 0.15000000596046448_f32);
t5277 = (t4636 * 0.15000000596046448_f32);
t5278 = (t4629 * 0.15000000596046448_f32);
t5279 = (t4630 * 0.15000000596046448_f32);
t5280 = (t4631 * 0.15000000596046448_f32);
t5281 = (t4629 * t5268);
t5282 = (t4630 * t5268);
t5283 = (t4631 * t5268);
t5284 = (axis[0] * 1.8000001907348633_f32);
t5285 = (axis[1] * 1.8000001907348633_f32);
t5286 = (axis[2] * 1.8000001907348633_f32);
t5287 = (t5284 + origin[0]);
t5288 = (t5285 + t5265);
t5289 = (t5286 + origin[2]);
t5290 = (t5281 + t5287);
t5291 = (t5282 + t5288);
t5292 = (t5283 + t5289);
out.push(Primitive{kind,shape:"box".into(),color:c5271 as u32,points:vec![[t5290, t5291, t5292], [t5278, t5279, t5280], [t5275, t5276, t5277], [t5272, t5273, t5274]]});
rng.cursor = rng.cursor.wrapping_add(1);
t5293 = rng.table[usize::from(rng.cursor.wrapping_add(0))];
t5294 = (t5293 * 11.0_f32);
c5295 = (t5294 as u8).wrapping_shl(2).wrapping_sub(108);
t5296 = (axis[0] * 0.20000000298023224_f32);
t5297 = (axis[1] * 0.20000000298023224_f32);
t5298 = (axis[2] * 0.20000000298023224_f32);
t5299 = (t4639 * 0.4000000059604645_f32);
t5300 = (t4640 * 0.4000000059604645_f32);
t5301 = (t4636 * 0.4000000059604645_f32);
t5302 = (t4629 * 0.30000001192092896_f32);
t5303 = (t4630 * 0.30000001192092896_f32);
t5304 = (t4631 * 0.30000001192092896_f32);
t5305 = (t4629 * t5268);
t5306 = (t4630 * t5268);
t5307 = (t4631 * t5268);
t5308 = (axis[0] * 1.6999998092651367_f32);
t5309 = (axis[1] * 1.6999998092651367_f32);
t5310 = (axis[2] * 1.6999998092651367_f32);
t5311 = (t5308 + origin[0]);
t5312 = (t5309 + t5266);
t5313 = (t5310 + origin[2]);
t5314 = (t5305 + t5311);
t5315 = (t5306 + t5312);
t5316 = (t5307 + t5313);
out.push(Primitive{kind,shape:"box".into(),color:c5295 as u32,points:vec![[t5314, t5315, t5316], [t5302, t5303, t5304], [t5299, t5300, t5301], [t5296, t5297, t5298]]});
rng.cursor = rng.cursor.wrapping_add(1);
t5317 = rng.table[usize::from(rng.cursor.wrapping_add(0))];
t5318 = (t5317 * 11.0_f32);
c5319 = (t5318 as u8).wrapping_shl(2).wrapping_sub(108);
t5320 = (axis[0] * 0.4000000059604645_f32);
t5321 = (axis[1] * 0.4000000059604645_f32);
t5322 = (axis[2] * 0.4000000059604645_f32);
t5323 = (t4639 * 0.30000001192092896_f32);
t5324 = (t4640 * 0.30000001192092896_f32);
t5325 = (t4636 * 0.30000001192092896_f32);
t5326 = (t4629 * 0.5_f32);
t5327 = (t4630 * 0.5_f32);
t5328 = (t4631 * 0.5_f32);
t5329 = (t4629 * t5268);
t5330 = (t4630 * t5268);
t5331 = (t4631 * t5268);
t5332 = (axis[0] * 1.9000000953674316_f32);
t5333 = (axis[1] * 1.9000000953674316_f32);
t5334 = (axis[2] * 1.9000000953674316_f32);
t5335 = (t5332 + origin[0]);
t5336 = (t5333 + t5267);
t5337 = (t5334 + origin[2]);
t5338 = (t5329 + t5335);
t5339 = (t5330 + t5336);
t5340 = (t5331 + t5337);
out.push(Primitive{kind,shape:"box".into(),color:c5319 as u32,points:vec![[t5338, t5339, t5340], [t5326, t5327, t5328], [t5323, t5324, t5325], [t5320, t5321, t5322]]});
rng.cursor = rng.cursor.wrapping_add(1);
t5341 = rng.table[usize::from(rng.cursor.wrapping_add(0))];
t5342 = (t5341 * 0.800000011920929_f32);
t5343 = (t5342 + 0.800000011920929_f32);
t5344 = (t5343 + t5268);
t5268 = t5344;
}
t5345 = (t4612 + 3.5_f32);
t5346 = (t4612 + 1.0_f32);
t5347 = (t5345 - 2.25_f32);
t5348 = (t5346 + 2.25_f32);
t5349 = (t5347 * 0.5_f32);
t5350 = (t5348 * 0.5_f32);
t5351 = (axis[0] * 0.5_f32);
t5352 = (axis[1] * 0.5_f32);
t5353 = (axis[2] * 0.5_f32);
t5354 = (t4639 * t5350);
t5355 = (t4640 * t5350);
t5356 = (t4636 * t5350);
t5357 = (t4629 * 3.5_f32);
t5358 = (t4630 * 3.5_f32);
t5359 = (t4631 * 3.5_f32);
t5360 = (t4629 * 4.5_f32);
t5361 = (t4630 * 4.5_f32);
t5362 = (t4631 * 4.5_f32);
t5363 = (axis[0] * 0.5_f32);
t5364 = (axis[1] * 0.5_f32);
t5365 = (axis[2] * 0.5_f32);
t5366 = (t5363 + origin[0]);
t5367 = (t5364 + t5350);
t5368 = (t5365 + origin[2]);
t5369 = (t5360 + t5366);
t5370 = (t5361 + t5367);
t5371 = (t5362 + t5368);
out.push(Primitive{kind,shape:"box".into(),color:144,points:vec![[t5369, t5370, t5371], [t5357, t5358, t5359], [t5354, t5355, t5356], [t5351, t5352, t5353]]});
t5372 = (axis[0] * 0.5_f32);
t5373 = (axis[1] * 0.5_f32);
t5374 = (axis[2] * 0.5_f32);
t5375 = (t4639 * t5350);
t5376 = (t4640 * t5350);
t5377 = (t4636 * t5350);
t5378 = (t4629 * 3.5_f32);
t5379 = (t4630 * 3.5_f32);
t5380 = (t4631 * 3.5_f32);
t5381 = (t4629 * 4.5_f32);
t5382 = (t4630 * 4.5_f32);
t5383 = (t4631 * 4.5_f32);
t5384 = (axis[0] * 0.5_f32);
t5385 = (axis[1] * 0.5_f32);
t5386 = (axis[2] * 0.5_f32);
t5387 = (t5384 + origin[0]);
t5388 = (t5385 + t5350);
t5389 = (t5386 + origin[2]);
t5390 = (t5387 - t5381);
t5391 = (t5388 - t5382);
t5392 = (t5389 - t5383);
out.push(Primitive{kind,shape:"box".into(),color:144,points:vec![[t5390, t5391, t5392], [t5378, t5379, t5380], [t5375, t5376, t5377], [t5372, t5373, t5374]]});
t5393 = (axis[0] * 0.5_f32);
t5394 = (axis[1] * 0.5_f32);
t5395 = (axis[2] * 0.5_f32);
t5396 = (t4639 * t5349);
t5397 = (t4640 * t5349);
t5398 = (t4636 * t5349);
t5399 = (t4629 * 1.0_f32);
t5400 = (t4630 * 1.0_f32);
t5401 = (t4631 * 1.0_f32);
t5402 = (axis[0] * 0.5_f32);
t5403 = (axis[1] * 0.5_f32);
t5404 = (axis[2] * 0.5_f32);
t5405 = (t5402 + origin[0]);
t5406 = (t5403 + t5349);
t5407 = (t5404 + origin[2]);
out.push(Primitive{kind,shape:"box".into(),color:144,points:vec![[t5405, t5406, t5407], [t5399, t5400, t5401], [t5396, t5397, t5398], [t5393, t5394, t5395]]});
t5408 = rng.table[usize::from(rng.cursor.wrapping_add(1))];
t5409 = (t5408 * 0.800000011920929_f32);
t5410 = (t5409 - 7.300000190734863_f32);
t5411 = (t5350 * 2.0_f32);
t5412 = (t5411 + 0.949999988079071_f32);
t5413 = (t5411 + 0.4000000059604645_f32);
t5414 = (t5411 - 0.20000000298023224_f32);
t5415 = t5410;
while (-1.5_f32 > t5415) {
rng.cursor = rng.cursor.wrapping_add(2);
t5416 = rng.table[usize::from(rng.cursor.wrapping_add(0))];
t5417 = (t5416 * 11.0_f32);
c5418 = (t5417 as u8).wrapping_shl(2).wrapping_sub(108);
t5419 = (axis[0] * 0.15000000596046448_f32);
t5420 = (axis[1] * 0.15000000596046448_f32);
t5421 = (axis[2] * 0.15000000596046448_f32);
t5422 = (t4639 * 0.15000000596046448_f32);
t5423 = (t4640 * 0.15000000596046448_f32);
t5424 = (t4636 * 0.15000000596046448_f32);
t5425 = (t4629 * 0.15000000596046448_f32);
t5426 = (t4630 * 0.15000000596046448_f32);
t5427 = (t4631 * 0.15000000596046448_f32);
t5428 = (t4629 * t5415);
t5429 = (t4630 * t5415);
t5430 = (t4631 * t5415);
t5431 = (axis[0] * 0.8000001907348633_f32);
t5432 = (axis[1] * 0.8000001907348633_f32);
t5433 = (axis[2] * 0.8000001907348633_f32);
t5434 = (t5431 + origin[0]);
t5435 = (t5432 + t5412);
t5436 = (t5433 + origin[2]);
t5437 = (t5428 + t5434);
t5438 = (t5429 + t5435);
t5439 = (t5430 + t5436);
out.push(Primitive{kind,shape:"box".into(),color:c5418 as u32,points:vec![[t5437, t5438, t5439], [t5425, t5426, t5427], [t5422, t5423, t5424], [t5419, t5420, t5421]]});
rng.cursor = rng.cursor.wrapping_add(1);
t5440 = rng.table[usize::from(rng.cursor.wrapping_add(0))];
t5441 = (t5440 * 11.0_f32);
c5442 = (t5441 as u8).wrapping_shl(2).wrapping_sub(108);
t5443 = (axis[0] * 0.20000000298023224_f32);
t5444 = (axis[1] * 0.20000000298023224_f32);
t5445 = (axis[2] * 0.20000000298023224_f32);
t5446 = (t4639 * 0.4000000059604645_f32);
t5447 = (t4640 * 0.4000000059604645_f32);
t5448 = (t4636 * 0.4000000059604645_f32);
t5449 = (t4629 * 0.30000001192092896_f32);
t5450 = (t4630 * 0.30000001192092896_f32);
t5451 = (t4631 * 0.30000001192092896_f32);
t5452 = (t4629 * t5415);
t5453 = (t4630 * t5415);
t5454 = (t4631 * t5415);
t5455 = (axis[0] * 0.6999998092651367_f32);
t5456 = (axis[1] * 0.6999998092651367_f32);
t5457 = (axis[2] * 0.6999998092651367_f32);
t5458 = (t5455 + origin[0]);
t5459 = (t5456 + t5413);
t5460 = (t5457 + origin[2]);
t5461 = (t5452 + t5458);
t5462 = (t5453 + t5459);
t5463 = (t5454 + t5460);
out.push(Primitive{kind,shape:"box".into(),color:c5442 as u32,points:vec![[t5461, t5462, t5463], [t5449, t5450, t5451], [t5446, t5447, t5448], [t5443, t5444, t5445]]});
rng.cursor = rng.cursor.wrapping_add(1);
t5464 = rng.table[usize::from(rng.cursor.wrapping_add(0))];
t5465 = (t5464 * 11.0_f32);
c5466 = (t5465 as u8).wrapping_shl(2).wrapping_sub(108);
t5467 = (axis[0] * 0.4000000059604645_f32);
t5468 = (axis[1] * 0.4000000059604645_f32);
t5469 = (axis[2] * 0.4000000059604645_f32);
t5470 = (t4639 * 0.30000001192092896_f32);
t5471 = (t4640 * 0.30000001192092896_f32);
t5472 = (t4636 * 0.30000001192092896_f32);
t5473 = (t4629 * 0.5_f32);
t5474 = (t4630 * 0.5_f32);
t5475 = (t4631 * 0.5_f32);
t5476 = (t4629 * t5415);
t5477 = (t4630 * t5415);
t5478 = (t4631 * t5415);
t5479 = (axis[0] * 0.9000000953674316_f32);
t5480 = (axis[1] * 0.9000000953674316_f32);
t5481 = (axis[2] * 0.9000000953674316_f32);
t5482 = (t5479 + origin[0]);
t5483 = (t5480 + t5414);
t5484 = (t5481 + origin[2]);
t5485 = (t5476 + t5482);
t5486 = (t5477 + t5483);
t5487 = (t5478 + t5484);
out.push(Primitive{kind,shape:"box".into(),color:c5466 as u32,points:vec![[t5485, t5486, t5487], [t5473, t5474, t5475], [t5470, t5471, t5472], [t5467, t5468, t5469]]});
t5488 = rng.table[usize::from(rng.cursor.wrapping_add(1))];
t5489 = (t5488 * 0.800000011920929_f32);
t5490 = (t5489 + 0.800000011920929_f32);
t5491 = (t5490 + t5415);
t5415 = t5491;
}
rng.cursor = rng.cursor.wrapping_add(2);
t5492 = rng.table[usize::from(rng.cursor.wrapping_add(0))];
t5493 = (t5492 * 0.800000011920929_f32);
t5494 = (t5493 + 1.7000000476837158_f32);
t5495 = (t5350 * 2.0_f32);
t5496 = (t5495 + 0.949999988079071_f32);
t5497 = (t5495 + 0.4000000059604645_f32);
t5498 = (t5495 - 0.20000000298023224_f32);
t5499 = t5494;
while (7.5_f32 > t5499) {
rng.cursor = rng.cursor.wrapping_add(1);
t5500 = rng.table[usize::from(rng.cursor.wrapping_add(0))];
t5501 = (t5500 * 11.0_f32);
c5502 = (t5501 as u8).wrapping_shl(2).wrapping_sub(108);
t5503 = (axis[0] * 0.15000000596046448_f32);
t5504 = (axis[1] * 0.15000000596046448_f32);
t5505 = (axis[2] * 0.15000000596046448_f32);
t5506 = (t4639 * 0.15000000596046448_f32);
t5507 = (t4640 * 0.15000000596046448_f32);
t5508 = (t4636 * 0.15000000596046448_f32);
t5509 = (t4629 * 0.15000000596046448_f32);
t5510 = (t4630 * 0.15000000596046448_f32);
t5511 = (t4631 * 0.15000000596046448_f32);
t5512 = (t4629 * t5499);
t5513 = (t4630 * t5499);
t5514 = (t4631 * t5499);
t5515 = (axis[0] * 0.8000001907348633_f32);
t5516 = (axis[1] * 0.8000001907348633_f32);
t5517 = (axis[2] * 0.8000001907348633_f32);
t5518 = (t5515 + origin[0]);
t5519 = (t5516 + t5496);
t5520 = (t5517 + origin[2]);
t5521 = (t5512 + t5518);
t5522 = (t5513 + t5519);
t5523 = (t5514 + t5520);
out.push(Primitive{kind,shape:"box".into(),color:c5502 as u32,points:vec![[t5521, t5522, t5523], [t5509, t5510, t5511], [t5506, t5507, t5508], [t5503, t5504, t5505]]});
rng.cursor = rng.cursor.wrapping_add(1);
t5524 = rng.table[usize::from(rng.cursor.wrapping_add(0))];
t5525 = (t5524 * 11.0_f32);
c5526 = (t5525 as u8).wrapping_shl(2).wrapping_sub(108);
t5527 = (axis[0] * 0.20000000298023224_f32);
t5528 = (axis[1] * 0.20000000298023224_f32);
t5529 = (axis[2] * 0.20000000298023224_f32);
t5530 = (t4639 * 0.4000000059604645_f32);
t5531 = (t4640 * 0.4000000059604645_f32);
t5532 = (t4636 * 0.4000000059604645_f32);
t5533 = (t4629 * 0.30000001192092896_f32);
t5534 = (t4630 * 0.30000001192092896_f32);
t5535 = (t4631 * 0.30000001192092896_f32);
t5536 = (t4629 * t5499);
t5537 = (t4630 * t5499);
t5538 = (t4631 * t5499);
t5539 = (axis[0] * 0.6999998092651367_f32);
t5540 = (axis[1] * 0.6999998092651367_f32);
t5541 = (axis[2] * 0.6999998092651367_f32);
t5542 = (t5539 + origin[0]);
t5543 = (t5540 + t5497);
t5544 = (t5541 + origin[2]);
t5545 = (t5536 + t5542);
t5546 = (t5537 + t5543);
t5547 = (t5538 + t5544);
out.push(Primitive{kind,shape:"box".into(),color:c5526 as u32,points:vec![[t5545, t5546, t5547], [t5533, t5534, t5535], [t5530, t5531, t5532], [t5527, t5528, t5529]]});
rng.cursor = rng.cursor.wrapping_add(1);
t5548 = rng.table[usize::from(rng.cursor.wrapping_add(0))];
t5549 = (t5548 * 11.0_f32);
c5550 = (t5549 as u8).wrapping_shl(2).wrapping_sub(108);
t5551 = (axis[0] * 0.4000000059604645_f32);
t5552 = (axis[1] * 0.4000000059604645_f32);
t5553 = (axis[2] * 0.4000000059604645_f32);
t5554 = (t4639 * 0.30000001192092896_f32);
t5555 = (t4640 * 0.30000001192092896_f32);
t5556 = (t4636 * 0.30000001192092896_f32);
t5557 = (t4629 * 0.5_f32);
t5558 = (t4630 * 0.5_f32);
t5559 = (t4631 * 0.5_f32);
t5560 = (t4629 * t5499);
t5561 = (t4630 * t5499);
t5562 = (t4631 * t5499);
t5563 = (axis[0] * 0.9000000953674316_f32);
t5564 = (axis[1] * 0.9000000953674316_f32);
t5565 = (axis[2] * 0.9000000953674316_f32);
t5566 = (t5563 + origin[0]);
t5567 = (t5564 + t5498);
t5568 = (t5565 + origin[2]);
t5569 = (t5560 + t5566);
t5570 = (t5561 + t5567);
t5571 = (t5562 + t5568);
out.push(Primitive{kind,shape:"box".into(),color:c5550 as u32,points:vec![[t5569, t5570, t5571], [t5557, t5558, t5559], [t5554, t5555, t5556], [t5551, t5552, t5553]]});
rng.cursor = rng.cursor.wrapping_add(1);
t5572 = rng.table[usize::from(rng.cursor.wrapping_add(0))];
t5573 = (t5572 * 0.800000011920929_f32);
t5574 = (t5573 + 0.800000011920929_f32);
t5575 = (t5574 + t5499);
t5499 = t5575;
}
t5576 = (t4612 + 3.5_f32);
t5577 = (t4612 + 1.0_f32);
t5578 = (t5576 - 2.75_f32);
t5579 = (t5577 + 2.75_f32);
t5580 = (t5578 * 0.5_f32);
t5581 = (t5579 * 0.5_f32);
t5582 = (axis[0] * 0.5_f32);
t5583 = (axis[1] * 0.5_f32);
t5584 = (axis[2] * 0.5_f32);
t5585 = (t4639 * t5581);
t5586 = (t4640 * t5581);
t5587 = (t4636 * t5581);
t5588 = (t4629 * 3.5_f32);
t5589 = (t4630 * 3.5_f32);
t5590 = (t4631 * 3.5_f32);
t5591 = (t4629 * 4.5_f32);
t5592 = (t4630 * 4.5_f32);
t5593 = (t4631 * 4.5_f32);
t5594 = (axis[0] * -0.5_f32);
t5595 = (axis[1] * -0.5_f32);
t5596 = (axis[2] * -0.5_f32);
t5597 = (t5594 + origin[0]);
t5598 = (t5595 + t5581);
t5599 = (t5596 + origin[2]);
t5600 = (t5591 + t5597);
t5601 = (t5592 + t5598);
t5602 = (t5593 + t5599);
out.push(Primitive{kind,shape:"box".into(),color:144,points:vec![[t5600, t5601, t5602], [t5588, t5589, t5590], [t5585, t5586, t5587], [t5582, t5583, t5584]]});
t5603 = (axis[0] * 0.5_f32);
t5604 = (axis[1] * 0.5_f32);
t5605 = (axis[2] * 0.5_f32);
t5606 = (t4639 * t5581);
t5607 = (t4640 * t5581);
t5608 = (t4636 * t5581);
t5609 = (t4629 * 3.5_f32);
t5610 = (t4630 * 3.5_f32);
t5611 = (t4631 * 3.5_f32);
t5612 = (t4629 * 4.5_f32);
t5613 = (t4630 * 4.5_f32);
t5614 = (t4631 * 4.5_f32);
t5615 = (axis[0] * -0.5_f32);
t5616 = (axis[1] * -0.5_f32);
t5617 = (axis[2] * -0.5_f32);
t5618 = (t5615 + origin[0]);
t5619 = (t5616 + t5581);
t5620 = (t5617 + origin[2]);
t5621 = (t5618 - t5612);
t5622 = (t5619 - t5613);
t5623 = (t5620 - t5614);
out.push(Primitive{kind,shape:"box".into(),color:144,points:vec![[t5621, t5622, t5623], [t5609, t5610, t5611], [t5606, t5607, t5608], [t5603, t5604, t5605]]});
t5624 = (axis[0] * 0.5_f32);
t5625 = (axis[1] * 0.5_f32);
t5626 = (axis[2] * 0.5_f32);
t5627 = (t4639 * t5580);
t5628 = (t4640 * t5580);
t5629 = (t4636 * t5580);
t5630 = (t4629 * 1.0_f32);
t5631 = (t4630 * 1.0_f32);
t5632 = (t4631 * 1.0_f32);
t5633 = (axis[0] * -0.5_f32);
t5634 = (axis[1] * -0.5_f32);
t5635 = (axis[2] * -0.5_f32);
t5636 = (t5633 + origin[0]);
t5637 = (t5634 + t5580);
t5638 = (t5635 + origin[2]);
out.push(Primitive{kind,shape:"box".into(),color:144,points:vec![[t5636, t5637, t5638], [t5630, t5631, t5632], [t5627, t5628, t5629], [t5624, t5625, t5626]]});
t5639 = rng.table[usize::from(rng.cursor.wrapping_add(1))];
t5640 = (t5639 * 0.800000011920929_f32);
t5641 = (t5640 - 7.300000190734863_f32);
t5642 = (t5581 * 2.0_f32);
t5643 = (t5642 + 0.949999988079071_f32);
t5644 = (t5642 + 0.4000000059604645_f32);
t5645 = (t5642 - 0.20000000298023224_f32);
t5646 = t5641;
while (-1.5_f32 > t5646) {
rng.cursor = rng.cursor.wrapping_add(2);
t5647 = rng.table[usize::from(rng.cursor.wrapping_add(0))];
t5648 = (t5647 * 11.0_f32);
c5649 = (t5648 as u8).wrapping_shl(2).wrapping_sub(108);
t5650 = (axis[0] * 0.15000000596046448_f32);
t5651 = (axis[1] * 0.15000000596046448_f32);
t5652 = (axis[2] * 0.15000000596046448_f32);
t5653 = (t4639 * 0.15000000596046448_f32);
t5654 = (t4640 * 0.15000000596046448_f32);
t5655 = (t4636 * 0.15000000596046448_f32);
t5656 = (t4629 * 0.15000000596046448_f32);
t5657 = (t4630 * 0.15000000596046448_f32);
t5658 = (t4631 * 0.15000000596046448_f32);
t5659 = (t4629 * t5646);
t5660 = (t4630 * t5646);
t5661 = (t4631 * t5646);
t5662 = (axis[0] * -0.19999980926513672_f32);
t5663 = (axis[1] * -0.19999980926513672_f32);
t5664 = (axis[2] * -0.19999980926513672_f32);
t5665 = (t5662 + origin[0]);
t5666 = (t5663 + t5643);
t5667 = (t5664 + origin[2]);
t5668 = (t5659 + t5665);
t5669 = (t5660 + t5666);
t5670 = (t5661 + t5667);
out.push(Primitive{kind,shape:"box".into(),color:c5649 as u32,points:vec![[t5668, t5669, t5670], [t5656, t5657, t5658], [t5653, t5654, t5655], [t5650, t5651, t5652]]});
rng.cursor = rng.cursor.wrapping_add(1);
t5671 = rng.table[usize::from(rng.cursor.wrapping_add(0))];
t5672 = (t5671 * 11.0_f32);
c5673 = (t5672 as u8).wrapping_shl(2).wrapping_sub(108);
t5674 = (axis[0] * 0.20000000298023224_f32);
t5675 = (axis[1] * 0.20000000298023224_f32);
t5676 = (axis[2] * 0.20000000298023224_f32);
t5677 = (t4639 * 0.4000000059604645_f32);
t5678 = (t4640 * 0.4000000059604645_f32);
t5679 = (t4636 * 0.4000000059604645_f32);
t5680 = (t4629 * 0.30000001192092896_f32);
t5681 = (t4630 * 0.30000001192092896_f32);
t5682 = (t4631 * 0.30000001192092896_f32);
t5683 = (t4629 * t5646);
t5684 = (t4630 * t5646);
t5685 = (t4631 * t5646);
t5686 = (axis[0] * -0.3000001907348633_f32);
t5687 = (axis[1] * -0.3000001907348633_f32);
t5688 = (axis[2] * -0.3000001907348633_f32);
t5689 = (t5686 + origin[0]);
t5690 = (t5687 + t5644);
t5691 = (t5688 + origin[2]);
t5692 = (t5683 + t5689);
t5693 = (t5684 + t5690);
t5694 = (t5685 + t5691);
out.push(Primitive{kind,shape:"box".into(),color:c5673 as u32,points:vec![[t5692, t5693, t5694], [t5680, t5681, t5682], [t5677, t5678, t5679], [t5674, t5675, t5676]]});
rng.cursor = rng.cursor.wrapping_add(1);
t5695 = rng.table[usize::from(rng.cursor.wrapping_add(0))];
t5696 = (t5695 * 11.0_f32);
c5697 = (t5696 as u8).wrapping_shl(2).wrapping_sub(108);
t5698 = (axis[0] * 0.4000000059604645_f32);
t5699 = (axis[1] * 0.4000000059604645_f32);
t5700 = (axis[2] * 0.4000000059604645_f32);
t5701 = (t4639 * 0.30000001192092896_f32);
t5702 = (t4640 * 0.30000001192092896_f32);
t5703 = (t4636 * 0.30000001192092896_f32);
t5704 = (t4629 * 0.5_f32);
t5705 = (t4630 * 0.5_f32);
t5706 = (t4631 * 0.5_f32);
t5707 = (t4629 * t5646);
t5708 = (t4630 * t5646);
t5709 = (t4631 * t5646);
t5710 = (axis[0] * -0.09999990463256836_f32);
t5711 = (axis[1] * -0.09999990463256836_f32);
t5712 = (axis[2] * -0.09999990463256836_f32);
t5713 = (t5710 + origin[0]);
t5714 = (t5711 + t5645);
t5715 = (t5712 + origin[2]);
t5716 = (t5707 + t5713);
t5717 = (t5708 + t5714);
t5718 = (t5709 + t5715);
out.push(Primitive{kind,shape:"box".into(),color:c5697 as u32,points:vec![[t5716, t5717, t5718], [t5704, t5705, t5706], [t5701, t5702, t5703], [t5698, t5699, t5700]]});
t5719 = rng.table[usize::from(rng.cursor.wrapping_add(1))];
t5720 = (t5719 * 0.800000011920929_f32);
t5721 = (t5720 + 0.800000011920929_f32);
t5722 = (t5721 + t5646);
t5646 = t5722;
}
rng.cursor = rng.cursor.wrapping_add(2);
t5723 = rng.table[usize::from(rng.cursor.wrapping_add(0))];
t5724 = (t5723 * 0.800000011920929_f32);
t5725 = (t5724 + 1.7000000476837158_f32);
t5726 = (t5581 * 2.0_f32);
t5727 = (t5726 + 0.949999988079071_f32);
t5728 = (t5726 + 0.4000000059604645_f32);
t5729 = (t5726 - 0.20000000298023224_f32);
t5730 = t5725;
while (7.5_f32 > t5730) {
rng.cursor = rng.cursor.wrapping_add(1);
t5731 = rng.table[usize::from(rng.cursor.wrapping_add(0))];
t5732 = (t5731 * 11.0_f32);
c5733 = (t5732 as u8).wrapping_shl(2).wrapping_sub(108);
t5734 = (axis[0] * 0.15000000596046448_f32);
t5735 = (axis[1] * 0.15000000596046448_f32);
t5736 = (axis[2] * 0.15000000596046448_f32);
t5737 = (t4639 * 0.15000000596046448_f32);
t5738 = (t4640 * 0.15000000596046448_f32);
t5739 = (t4636 * 0.15000000596046448_f32);
t5740 = (t4629 * 0.15000000596046448_f32);
t5741 = (t4630 * 0.15000000596046448_f32);
t5742 = (t4631 * 0.15000000596046448_f32);
t5743 = (t4629 * t5730);
t5744 = (t4630 * t5730);
t5745 = (t4631 * t5730);
t5746 = (axis[0] * -0.19999980926513672_f32);
t5747 = (axis[1] * -0.19999980926513672_f32);
t5748 = (axis[2] * -0.19999980926513672_f32);
t5749 = (t5746 + origin[0]);
t5750 = (t5747 + t5727);
t5751 = (t5748 + origin[2]);
t5752 = (t5743 + t5749);
t5753 = (t5744 + t5750);
t5754 = (t5745 + t5751);
out.push(Primitive{kind,shape:"box".into(),color:c5733 as u32,points:vec![[t5752, t5753, t5754], [t5740, t5741, t5742], [t5737, t5738, t5739], [t5734, t5735, t5736]]});
rng.cursor = rng.cursor.wrapping_add(1);
t5755 = rng.table[usize::from(rng.cursor.wrapping_add(0))];
t5756 = (t5755 * 11.0_f32);
c5757 = (t5756 as u8).wrapping_shl(2).wrapping_sub(108);
t5758 = (axis[0] * 0.20000000298023224_f32);
t5759 = (axis[1] * 0.20000000298023224_f32);
t5760 = (axis[2] * 0.20000000298023224_f32);
t5761 = (t4639 * 0.4000000059604645_f32);
t5762 = (t4640 * 0.4000000059604645_f32);
t5763 = (t4636 * 0.4000000059604645_f32);
t5764 = (t4629 * 0.30000001192092896_f32);
t5765 = (t4630 * 0.30000001192092896_f32);
t5766 = (t4631 * 0.30000001192092896_f32);
t5767 = (t4629 * t5730);
t5768 = (t4630 * t5730);
t5769 = (t4631 * t5730);
t5770 = (axis[0] * -0.3000001907348633_f32);
t5771 = (axis[1] * -0.3000001907348633_f32);
t5772 = (axis[2] * -0.3000001907348633_f32);
t5773 = (t5770 + origin[0]);
t5774 = (t5771 + t5728);
t5775 = (t5772 + origin[2]);
t5776 = (t5767 + t5773);
t5777 = (t5768 + t5774);
t5778 = (t5769 + t5775);
out.push(Primitive{kind,shape:"box".into(),color:c5757 as u32,points:vec![[t5776, t5777, t5778], [t5764, t5765, t5766], [t5761, t5762, t5763], [t5758, t5759, t5760]]});
rng.cursor = rng.cursor.wrapping_add(1);
t5779 = rng.table[usize::from(rng.cursor.wrapping_add(0))];
t5780 = (t5779 * 11.0_f32);
c5781 = (t5780 as u8).wrapping_shl(2).wrapping_sub(108);
t5782 = (axis[0] * 0.4000000059604645_f32);
t5783 = (axis[1] * 0.4000000059604645_f32);
t5784 = (axis[2] * 0.4000000059604645_f32);
t5785 = (t4639 * 0.30000001192092896_f32);
t5786 = (t4640 * 0.30000001192092896_f32);
t5787 = (t4636 * 0.30000001192092896_f32);
t5788 = (t4629 * 0.5_f32);
t5789 = (t4630 * 0.5_f32);
t5790 = (t4631 * 0.5_f32);
t5791 = (t4629 * t5730);
t5792 = (t4630 * t5730);
t5793 = (t4631 * t5730);
t5794 = (axis[0] * -0.09999990463256836_f32);
t5795 = (axis[1] * -0.09999990463256836_f32);
t5796 = (axis[2] * -0.09999990463256836_f32);
t5797 = (t5794 + origin[0]);
t5798 = (t5795 + t5729);
t5799 = (t5796 + origin[2]);
t5800 = (t5791 + t5797);
t5801 = (t5792 + t5798);
t5802 = (t5793 + t5799);
out.push(Primitive{kind,shape:"box".into(),color:c5781 as u32,points:vec![[t5800, t5801, t5802], [t5788, t5789, t5790], [t5785, t5786, t5787], [t5782, t5783, t5784]]});
rng.cursor = rng.cursor.wrapping_add(1);
t5803 = rng.table[usize::from(rng.cursor.wrapping_add(0))];
t5804 = (t5803 * 0.800000011920929_f32);
t5805 = (t5804 + 0.800000011920929_f32);
t5806 = (t5805 + t5730);
t5730 = t5806;
}
t5807 = (t4612 + 3.5_f32);
t5808 = (t4612 + 1.0_f32);
t5809 = (t5807 - 3.25_f32);
t5810 = (t5808 + 3.25_f32);
t5811 = (t5809 * 0.5_f32);
t5812 = (t5810 * 0.5_f32);
t5813 = (axis[0] * 0.5_f32);
t5814 = (axis[1] * 0.5_f32);
t5815 = (axis[2] * 0.5_f32);
t5816 = (t4639 * t5812);
t5817 = (t4640 * t5812);
t5818 = (t4636 * t5812);
t5819 = (t4629 * 3.5_f32);
t5820 = (t4630 * 3.5_f32);
t5821 = (t4631 * 3.5_f32);
t5822 = (t4629 * 4.5_f32);
t5823 = (t4630 * 4.5_f32);
t5824 = (t4631 * 4.5_f32);
t5825 = (axis[0] * -1.5_f32);
t5826 = (axis[1] * -1.5_f32);
t5827 = (axis[2] * -1.5_f32);
t5828 = (t5825 + origin[0]);
t5829 = (t5826 + t5812);
t5830 = (t5827 + origin[2]);
t5831 = (t5822 + t5828);
t5832 = (t5823 + t5829);
t5833 = (t5824 + t5830);
out.push(Primitive{kind,shape:"box".into(),color:144,points:vec![[t5831, t5832, t5833], [t5819, t5820, t5821], [t5816, t5817, t5818], [t5813, t5814, t5815]]});
t5834 = (axis[0] * 0.5_f32);
t5835 = (axis[1] * 0.5_f32);
t5836 = (axis[2] * 0.5_f32);
t5837 = (t4639 * t5812);
t5838 = (t4640 * t5812);
t5839 = (t4636 * t5812);
t5840 = (t4629 * 3.5_f32);
t5841 = (t4630 * 3.5_f32);
t5842 = (t4631 * 3.5_f32);
t5843 = (t4629 * 4.5_f32);
t5844 = (t4630 * 4.5_f32);
t5845 = (t4631 * 4.5_f32);
t5846 = (axis[0] * -1.5_f32);
t5847 = (axis[1] * -1.5_f32);
t5848 = (axis[2] * -1.5_f32);
t5849 = (t5846 + origin[0]);
t5850 = (t5847 + t5812);
t5851 = (t5848 + origin[2]);
t5852 = (t5849 - t5843);
t5853 = (t5850 - t5844);
t5854 = (t5851 - t5845);
out.push(Primitive{kind,shape:"box".into(),color:144,points:vec![[t5852, t5853, t5854], [t5840, t5841, t5842], [t5837, t5838, t5839], [t5834, t5835, t5836]]});
t5855 = (axis[0] * 0.5_f32);
t5856 = (axis[1] * 0.5_f32);
t5857 = (axis[2] * 0.5_f32);
t5858 = (t4639 * t5811);
t5859 = (t4640 * t5811);
t5860 = (t4636 * t5811);
t5861 = (t4629 * 1.0_f32);
t5862 = (t4630 * 1.0_f32);
t5863 = (t4631 * 1.0_f32);
t5864 = (axis[0] * -1.5_f32);
t5865 = (axis[1] * -1.5_f32);
t5866 = (axis[2] * -1.5_f32);
t5867 = (t5864 + origin[0]);
t5868 = (t5865 + t5811);
t5869 = (t5866 + origin[2]);
out.push(Primitive{kind,shape:"box".into(),color:144,points:vec![[t5867, t5868, t5869], [t5861, t5862, t5863], [t5858, t5859, t5860], [t5855, t5856, t5857]]});
t5870 = rng.table[usize::from(rng.cursor.wrapping_add(1))];
t5871 = (t5870 * 0.800000011920929_f32);
t5872 = (t5871 - 7.300000190734863_f32);
t5873 = (t5812 * 2.0_f32);
t5874 = (t5873 + 0.949999988079071_f32);
t5875 = (t5873 + 0.4000000059604645_f32);
t5876 = (t5873 - 0.20000000298023224_f32);
t5877 = t5872;
while (-1.5_f32 > t5877) {
rng.cursor = rng.cursor.wrapping_add(2);
t5878 = rng.table[usize::from(rng.cursor.wrapping_add(0))];
t5879 = (t5878 * 11.0_f32);
c5880 = (t5879 as u8).wrapping_shl(2).wrapping_sub(108);
t5881 = (axis[0] * 0.15000000596046448_f32);
t5882 = (axis[1] * 0.15000000596046448_f32);
t5883 = (axis[2] * 0.15000000596046448_f32);
t5884 = (t4639 * 0.15000000596046448_f32);
t5885 = (t4640 * 0.15000000596046448_f32);
t5886 = (t4636 * 0.15000000596046448_f32);
t5887 = (t4629 * 0.15000000596046448_f32);
t5888 = (t4630 * 0.15000000596046448_f32);
t5889 = (t4631 * 0.15000000596046448_f32);
t5890 = (t4629 * t5877);
t5891 = (t4630 * t5877);
t5892 = (t4631 * t5877);
t5893 = (axis[0] * -1.1999998092651367_f32);
t5894 = (axis[1] * -1.1999998092651367_f32);
t5895 = (axis[2] * -1.1999998092651367_f32);
t5896 = (t5893 + origin[0]);
t5897 = (t5894 + t5874);
t5898 = (t5895 + origin[2]);
t5899 = (t5890 + t5896);
t5900 = (t5891 + t5897);
t5901 = (t5892 + t5898);
out.push(Primitive{kind,shape:"box".into(),color:c5880 as u32,points:vec![[t5899, t5900, t5901], [t5887, t5888, t5889], [t5884, t5885, t5886], [t5881, t5882, t5883]]});
rng.cursor = rng.cursor.wrapping_add(1);
t5902 = rng.table[usize::from(rng.cursor.wrapping_add(0))];
t5903 = (t5902 * 11.0_f32);
c5904 = (t5903 as u8).wrapping_shl(2).wrapping_sub(108);
t5905 = (axis[0] * 0.20000000298023224_f32);
t5906 = (axis[1] * 0.20000000298023224_f32);
t5907 = (axis[2] * 0.20000000298023224_f32);
t5908 = (t4639 * 0.4000000059604645_f32);
t5909 = (t4640 * 0.4000000059604645_f32);
t5910 = (t4636 * 0.4000000059604645_f32);
t5911 = (t4629 * 0.30000001192092896_f32);
t5912 = (t4630 * 0.30000001192092896_f32);
t5913 = (t4631 * 0.30000001192092896_f32);
t5914 = (t4629 * t5877);
t5915 = (t4630 * t5877);
t5916 = (t4631 * t5877);
t5917 = (axis[0] * -1.3000001907348633_f32);
t5918 = (axis[1] * -1.3000001907348633_f32);
t5919 = (axis[2] * -1.3000001907348633_f32);
t5920 = (t5917 + origin[0]);
t5921 = (t5918 + t5875);
t5922 = (t5919 + origin[2]);
t5923 = (t5914 + t5920);
t5924 = (t5915 + t5921);
t5925 = (t5916 + t5922);
out.push(Primitive{kind,shape:"box".into(),color:c5904 as u32,points:vec![[t5923, t5924, t5925], [t5911, t5912, t5913], [t5908, t5909, t5910], [t5905, t5906, t5907]]});
rng.cursor = rng.cursor.wrapping_add(1);
t5926 = rng.table[usize::from(rng.cursor.wrapping_add(0))];
t5927 = (t5926 * 11.0_f32);
c5928 = (t5927 as u8).wrapping_shl(2).wrapping_sub(108);
t5929 = (axis[0] * 0.4000000059604645_f32);
t5930 = (axis[1] * 0.4000000059604645_f32);
t5931 = (axis[2] * 0.4000000059604645_f32);
t5932 = (t4639 * 0.30000001192092896_f32);
t5933 = (t4640 * 0.30000001192092896_f32);
t5934 = (t4636 * 0.30000001192092896_f32);
t5935 = (t4629 * 0.5_f32);
t5936 = (t4630 * 0.5_f32);
t5937 = (t4631 * 0.5_f32);
t5938 = (t4629 * t5877);
t5939 = (t4630 * t5877);
t5940 = (t4631 * t5877);
t5941 = (axis[0] * -1.0999999046325684_f32);
t5942 = (axis[1] * -1.0999999046325684_f32);
t5943 = (axis[2] * -1.0999999046325684_f32);
t5944 = (t5941 + origin[0]);
t5945 = (t5942 + t5876);
t5946 = (t5943 + origin[2]);
t5947 = (t5938 + t5944);
t5948 = (t5939 + t5945);
t5949 = (t5940 + t5946);
out.push(Primitive{kind,shape:"box".into(),color:c5928 as u32,points:vec![[t5947, t5948, t5949], [t5935, t5936, t5937], [t5932, t5933, t5934], [t5929, t5930, t5931]]});
t5950 = rng.table[usize::from(rng.cursor.wrapping_add(1))];
t5951 = (t5950 * 0.800000011920929_f32);
t5952 = (t5951 + 0.800000011920929_f32);
t5953 = (t5952 + t5877);
t5877 = t5953;
}
rng.cursor = rng.cursor.wrapping_add(2);
t5954 = rng.table[usize::from(rng.cursor.wrapping_add(0))];
t5955 = (t5954 * 0.800000011920929_f32);
t5956 = (t5955 + 1.7000000476837158_f32);
t5957 = (t5812 * 2.0_f32);
t5958 = (t5957 + 0.949999988079071_f32);
t5959 = (t5957 + 0.4000000059604645_f32);
t5960 = (t5957 - 0.20000000298023224_f32);
t5961 = t5956;
while (7.5_f32 > t5961) {
rng.cursor = rng.cursor.wrapping_add(1);
t5962 = rng.table[usize::from(rng.cursor.wrapping_add(0))];
t5963 = (t5962 * 11.0_f32);
c5964 = (t5963 as u8).wrapping_shl(2).wrapping_sub(108);
t5965 = (axis[0] * 0.15000000596046448_f32);
t5966 = (axis[1] * 0.15000000596046448_f32);
t5967 = (axis[2] * 0.15000000596046448_f32);
t5968 = (t4639 * 0.15000000596046448_f32);
t5969 = (t4640 * 0.15000000596046448_f32);
t5970 = (t4636 * 0.15000000596046448_f32);
t5971 = (t4629 * 0.15000000596046448_f32);
t5972 = (t4630 * 0.15000000596046448_f32);
t5973 = (t4631 * 0.15000000596046448_f32);
t5974 = (t4629 * t5961);
t5975 = (t4630 * t5961);
t5976 = (t4631 * t5961);
t5977 = (axis[0] * -1.1999998092651367_f32);
t5978 = (axis[1] * -1.1999998092651367_f32);
t5979 = (axis[2] * -1.1999998092651367_f32);
t5980 = (t5977 + origin[0]);
t5981 = (t5978 + t5958);
t5982 = (t5979 + origin[2]);
t5983 = (t5974 + t5980);
t5984 = (t5975 + t5981);
t5985 = (t5976 + t5982);
out.push(Primitive{kind,shape:"box".into(),color:c5964 as u32,points:vec![[t5983, t5984, t5985], [t5971, t5972, t5973], [t5968, t5969, t5970], [t5965, t5966, t5967]]});
rng.cursor = rng.cursor.wrapping_add(1);
t5986 = rng.table[usize::from(rng.cursor.wrapping_add(0))];
t5987 = (t5986 * 11.0_f32);
c5988 = (t5987 as u8).wrapping_shl(2).wrapping_sub(108);
t5989 = (axis[0] * 0.20000000298023224_f32);
t5990 = (axis[1] * 0.20000000298023224_f32);
t5991 = (axis[2] * 0.20000000298023224_f32);
t5992 = (t4639 * 0.4000000059604645_f32);
t5993 = (t4640 * 0.4000000059604645_f32);
t5994 = (t4636 * 0.4000000059604645_f32);
t5995 = (t4629 * 0.30000001192092896_f32);
t5996 = (t4630 * 0.30000001192092896_f32);
t5997 = (t4631 * 0.30000001192092896_f32);
t5998 = (t4629 * t5961);
t5999 = (t4630 * t5961);
t6000 = (t4631 * t5961);
t6001 = (axis[0] * -1.3000001907348633_f32);
t6002 = (axis[1] * -1.3000001907348633_f32);
t6003 = (axis[2] * -1.3000001907348633_f32);
t6004 = (t6001 + origin[0]);
t6005 = (t6002 + t5959);
t6006 = (t6003 + origin[2]);
t6007 = (t5998 + t6004);
t6008 = (t5999 + t6005);
t6009 = (t6000 + t6006);
out.push(Primitive{kind,shape:"box".into(),color:c5988 as u32,points:vec![[t6007, t6008, t6009], [t5995, t5996, t5997], [t5992, t5993, t5994], [t5989, t5990, t5991]]});
rng.cursor = rng.cursor.wrapping_add(1);
t6010 = rng.table[usize::from(rng.cursor.wrapping_add(0))];
t6011 = (t6010 * 11.0_f32);
c6012 = (t6011 as u8).wrapping_shl(2).wrapping_sub(108);
t6013 = (axis[0] * 0.4000000059604645_f32);
t6014 = (axis[1] * 0.4000000059604645_f32);
t6015 = (axis[2] * 0.4000000059604645_f32);
t6016 = (t4639 * 0.30000001192092896_f32);
t6017 = (t4640 * 0.30000001192092896_f32);
t6018 = (t4636 * 0.30000001192092896_f32);
t6019 = (t4629 * 0.5_f32);
t6020 = (t4630 * 0.5_f32);
t6021 = (t4631 * 0.5_f32);
t6022 = (t4629 * t5961);
t6023 = (t4630 * t5961);
t6024 = (t4631 * t5961);
t6025 = (axis[0] * -1.0999999046325684_f32);
t6026 = (axis[1] * -1.0999999046325684_f32);
t6027 = (axis[2] * -1.0999999046325684_f32);
t6028 = (t6025 + origin[0]);
t6029 = (t6026 + t5960);
t6030 = (t6027 + origin[2]);
t6031 = (t6022 + t6028);
t6032 = (t6023 + t6029);
t6033 = (t6024 + t6030);
out.push(Primitive{kind,shape:"box".into(),color:c6012 as u32,points:vec![[t6031, t6032, t6033], [t6019, t6020, t6021], [t6016, t6017, t6018], [t6013, t6014, t6015]]});
rng.cursor = rng.cursor.wrapping_add(1);
t6034 = rng.table[usize::from(rng.cursor.wrapping_add(0))];
t6035 = (t6034 * 0.800000011920929_f32);
t6036 = (t6035 + 0.800000011920929_f32);
t6037 = (t6036 + t5961);
t5961 = t6037;
}
t6038 = (t4612 + 1.0_f32);
t6039 = (t6038 + 3.6500000953674316_f32);
t6040 = (t6039 * 0.5_f32);
t6041 = (axis[0] * 0.5_f32);
t6042 = (axis[1] * 0.5_f32);
t6043 = (axis[2] * 0.5_f32);
t6044 = (t4639 * t6040);
t6045 = (t4640 * t6040);
t6046 = (t4636 * t6040);
t6047 = (t4629 * 3.5_f32);
t6048 = (t4630 * 3.5_f32);
t6049 = (t4631 * 3.5_f32);
t6050 = (t4629 * 4.5_f32);
t6051 = (t4630 * 4.5_f32);
t6052 = (t4631 * 4.5_f32);
t6053 = (axis[0] * -2.3000001907348633_f32);
t6054 = (axis[1] * -2.3000001907348633_f32);
t6055 = (axis[2] * -2.3000001907348633_f32);
t6056 = (t6053 + origin[0]);
t6057 = (t6054 + t6040);
t6058 = (t6055 + origin[2]);
t6059 = (t6050 + t6056);
t6060 = (t6051 + t6057);
t6061 = (t6052 + t6058);
out.push(Primitive{kind,shape:"box".into(),color:144,points:vec![[t6059, t6060, t6061], [t6047, t6048, t6049], [t6044, t6045, t6046], [t6041, t6042, t6043]]});
t6062 = (axis[0] * 0.5_f32);
t6063 = (axis[1] * 0.5_f32);
t6064 = (axis[2] * 0.5_f32);
t6065 = (t4639 * t6040);
t6066 = (t4640 * t6040);
t6067 = (t4636 * t6040);
t6068 = (t4629 * 3.5_f32);
t6069 = (t4630 * 3.5_f32);
t6070 = (t4631 * 3.5_f32);
t6071 = (t4629 * 4.5_f32);
t6072 = (t4630 * 4.5_f32);
t6073 = (t4631 * 4.5_f32);
t6074 = (axis[0] * -2.3000001907348633_f32);
t6075 = (axis[1] * -2.3000001907348633_f32);
t6076 = (axis[2] * -2.3000001907348633_f32);
t6077 = (t6074 + origin[0]);
t6078 = (t6075 + t6040);
t6079 = (t6076 + origin[2]);
t6080 = (t6077 - t6071);
t6081 = (t6078 - t6072);
t6082 = (t6079 - t6073);
out.push(Primitive{kind,shape:"box".into(),color:144,points:vec![[t6080, t6081, t6082], [t6068, t6069, t6070], [t6065, t6066, t6067], [t6062, t6063, t6064]]});
t6083 = (t6040 * 2.0_f32);
t6084 = (axis[0] * 0.5_f32);
t6085 = (axis[1] * 0.5_f32);
t6086 = (axis[2] * 0.5_f32);
t6087 = (t4639 * 0.5_f32);
t6088 = (t4640 * 0.5_f32);
t6089 = (t4636 * 0.5_f32);
t6090 = (t4629 * 1.0_f32);
t6091 = (t4630 * 1.0_f32);
t6092 = (t4631 * 1.0_f32);
t6093 = (axis[0] * -2.3000001907348633_f32);
t6094 = (axis[1] * -2.3000001907348633_f32);
t6095 = (axis[2] * -2.3000001907348633_f32);
t6096 = (t6083 - 0.5_f32);
t6097 = (t6093 + origin[0]);
t6098 = (t6094 + t6096);
t6099 = (t6095 + origin[2]);
out.push(Primitive{kind,shape:"box".into(),color:144,points:vec![[t6097, t6098, t6099], [t6090, t6091, t6092], [t6087, t6088, t6089], [t6084, t6085, t6086]]});
rng.cursor = rng.cursor.wrapping_add(1);
t6100 = rng.table[usize::from(rng.cursor.wrapping_add(0))];
t6101 = (t6100 * 0.800000011920929_f32);
t6102 = (t6101 - 7.5_f32);
t6103 = (t6083 + 0.949999988079071_f32);
t6104 = (t6083 + 0.4000000059604645_f32);
t6105 = (t6083 - 0.20000000298023224_f32);
t6106 = t6102;
while (7.5_f32 > t6106) {
rng.cursor = rng.cursor.wrapping_add(1);
t6107 = rng.table[usize::from(rng.cursor.wrapping_add(0))];
t6108 = (t6107 * 11.0_f32);
c6109 = (t6108 as u8).wrapping_shl(2).wrapping_sub(108);
t6110 = (axis[0] * 0.15000000596046448_f32);
t6111 = (axis[1] * 0.15000000596046448_f32);
t6112 = (axis[2] * 0.15000000596046448_f32);
t6113 = (t4639 * 0.15000000596046448_f32);
t6114 = (t4640 * 0.15000000596046448_f32);
t6115 = (t4636 * 0.15000000596046448_f32);
t6116 = (t4629 * 0.15000000596046448_f32);
t6117 = (t4630 * 0.15000000596046448_f32);
t6118 = (t4631 * 0.15000000596046448_f32);
t6119 = (t4629 * t6106);
t6120 = (t4630 * t6106);
t6121 = (t4631 * t6106);
t6122 = (axis[0] * -2.0_f32);
t6123 = (axis[1] * -2.0_f32);
t6124 = (axis[2] * -2.0_f32);
t6125 = (t6122 + origin[0]);
t6126 = (t6123 + t6103);
t6127 = (t6124 + origin[2]);
t6128 = (t6119 + t6125);
t6129 = (t6120 + t6126);
t6130 = (t6121 + t6127);
out.push(Primitive{kind,shape:"box".into(),color:c6109 as u32,points:vec![[t6128, t6129, t6130], [t6116, t6117, t6118], [t6113, t6114, t6115], [t6110, t6111, t6112]]});
rng.cursor = rng.cursor.wrapping_add(1);
t6131 = rng.table[usize::from(rng.cursor.wrapping_add(0))];
t6132 = (t6131 * 11.0_f32);
c6133 = (t6132 as u8).wrapping_shl(2).wrapping_sub(108);
t6134 = (axis[0] * 0.20000000298023224_f32);
t6135 = (axis[1] * 0.20000000298023224_f32);
t6136 = (axis[2] * 0.20000000298023224_f32);
t6137 = (t4639 * 0.4000000059604645_f32);
t6138 = (t4640 * 0.4000000059604645_f32);
t6139 = (t4636 * 0.4000000059604645_f32);
t6140 = (t4629 * 0.30000001192092896_f32);
t6141 = (t4630 * 0.30000001192092896_f32);
t6142 = (t4631 * 0.30000001192092896_f32);
t6143 = (t4629 * t6106);
t6144 = (t4630 * t6106);
t6145 = (t4631 * t6106);
t6146 = (axis[0] * -2.1000003814697266_f32);
t6147 = (axis[1] * -2.1000003814697266_f32);
t6148 = (axis[2] * -2.1000003814697266_f32);
t6149 = (t6146 + origin[0]);
t6150 = (t6147 + t6104);
t6151 = (t6148 + origin[2]);
t6152 = (t6143 + t6149);
t6153 = (t6144 + t6150);
t6154 = (t6145 + t6151);
out.push(Primitive{kind,shape:"box".into(),color:c6133 as u32,points:vec![[t6152, t6153, t6154], [t6140, t6141, t6142], [t6137, t6138, t6139], [t6134, t6135, t6136]]});
rng.cursor = rng.cursor.wrapping_add(1);
t6155 = rng.table[usize::from(rng.cursor.wrapping_add(0))];
t6156 = (t6155 * 11.0_f32);
c6157 = (t6156 as u8).wrapping_shl(2).wrapping_sub(108);
t6158 = (axis[0] * 0.4000000059604645_f32);
t6159 = (axis[1] * 0.4000000059604645_f32);
t6160 = (axis[2] * 0.4000000059604645_f32);
t6161 = (t4639 * 0.30000001192092896_f32);
t6162 = (t4640 * 0.30000001192092896_f32);
t6163 = (t4636 * 0.30000001192092896_f32);
t6164 = (t4629 * 0.5_f32);
t6165 = (t4630 * 0.5_f32);
t6166 = (t4631 * 0.5_f32);
t6167 = (t4629 * t6106);
t6168 = (t4630 * t6106);
t6169 = (t4631 * t6106);
t6170 = (axis[0] * -1.9000000953674316_f32);
t6171 = (axis[1] * -1.9000000953674316_f32);
t6172 = (axis[2] * -1.9000000953674316_f32);
t6173 = (t6170 + origin[0]);
t6174 = (t6171 + t6105);
t6175 = (t6172 + origin[2]);
t6176 = (t6167 + t6173);
t6177 = (t6168 + t6174);
t6178 = (t6169 + t6175);
out.push(Primitive{kind,shape:"box".into(),color:c6157 as u32,points:vec![[t6176, t6177, t6178], [t6164, t6165, t6166], [t6161, t6162, t6163], [t6158, t6159, t6160]]});
rng.cursor = rng.cursor.wrapping_add(1);
t6179 = rng.table[usize::from(rng.cursor.wrapping_add(0))];
t6180 = (t6179 * 0.800000011920929_f32);
t6181 = (t6180 + 0.800000011920929_f32);
t6182 = (t6181 + t6106);
t6106 = t6182;
}
t6183 = (t4612 + 1.0_f32);
t6184 = (t6183 + 4.150000095367432_f32);
t6185 = (t6184 * 0.5_f32);
t6186 = (axis[0] * 0.5_f32);
t6187 = (axis[1] * 0.5_f32);
t6188 = (axis[2] * 0.5_f32);
t6189 = (t4639 * t6185);
t6190 = (t4640 * t6185);
t6191 = (t4636 * t6185);
t6192 = (t4629 * 3.5_f32);
t6193 = (t4630 * 3.5_f32);
t6194 = (t4631 * 3.5_f32);
t6195 = (t4629 * 4.5_f32);
t6196 = (t4630 * 4.5_f32);
t6197 = (t4631 * 4.5_f32);
t6198 = (axis[0] * -3.3000001907348633_f32);
t6199 = (axis[1] * -3.3000001907348633_f32);
t6200 = (axis[2] * -3.3000001907348633_f32);
t6201 = (t6198 + origin[0]);
t6202 = (t6199 + t6185);
t6203 = (t6200 + origin[2]);
t6204 = (t6195 + t6201);
t6205 = (t6196 + t6202);
t6206 = (t6197 + t6203);
out.push(Primitive{kind,shape:"box".into(),color:144,points:vec![[t6204, t6205, t6206], [t6192, t6193, t6194], [t6189, t6190, t6191], [t6186, t6187, t6188]]});
t6207 = (axis[0] * 0.5_f32);
t6208 = (axis[1] * 0.5_f32);
t6209 = (axis[2] * 0.5_f32);
t6210 = (t4639 * t6185);
t6211 = (t4640 * t6185);
t6212 = (t4636 * t6185);
t6213 = (t4629 * 3.5_f32);
t6214 = (t4630 * 3.5_f32);
t6215 = (t4631 * 3.5_f32);
t6216 = (t4629 * 4.5_f32);
t6217 = (t4630 * 4.5_f32);
t6218 = (t4631 * 4.5_f32);
t6219 = (axis[0] * -3.3000001907348633_f32);
t6220 = (axis[1] * -3.3000001907348633_f32);
t6221 = (axis[2] * -3.3000001907348633_f32);
t6222 = (t6219 + origin[0]);
t6223 = (t6220 + t6185);
t6224 = (t6221 + origin[2]);
t6225 = (t6222 - t6216);
t6226 = (t6223 - t6217);
t6227 = (t6224 - t6218);
out.push(Primitive{kind,shape:"box".into(),color:144,points:vec![[t6225, t6226, t6227], [t6213, t6214, t6215], [t6210, t6211, t6212], [t6207, t6208, t6209]]});
t6228 = (t6185 * 2.0_f32);
t6229 = (axis[0] * 0.5_f32);
t6230 = (axis[1] * 0.5_f32);
t6231 = (axis[2] * 0.5_f32);
t6232 = (t4639 * 0.5_f32);
t6233 = (t4640 * 0.5_f32);
t6234 = (t4636 * 0.5_f32);
t6235 = (t4629 * 1.0_f32);
t6236 = (t4630 * 1.0_f32);
t6237 = (t4631 * 1.0_f32);
t6238 = (axis[0] * -3.3000001907348633_f32);
t6239 = (axis[1] * -3.3000001907348633_f32);
t6240 = (axis[2] * -3.3000001907348633_f32);
t6241 = (t6228 - 0.5_f32);
t6242 = (t6238 + origin[0]);
t6243 = (t6239 + t6241);
t6244 = (t6240 + origin[2]);
out.push(Primitive{kind,shape:"box".into(),color:144,points:vec![[t6242, t6243, t6244], [t6235, t6236, t6237], [t6232, t6233, t6234], [t6229, t6230, t6231]]});
rng.cursor = rng.cursor.wrapping_add(1);
t6245 = rng.table[usize::from(rng.cursor.wrapping_add(0))];
t6246 = (t6245 * 0.800000011920929_f32);
t6247 = (t6246 - 7.5_f32);
t6248 = (t6228 + 0.949999988079071_f32);
t6249 = (t6228 + 0.4000000059604645_f32);
t6250 = (t6228 - 0.20000000298023224_f32);
t6251 = t6247;
while (7.5_f32 > t6251) {
rng.cursor = rng.cursor.wrapping_add(1);
t6252 = rng.table[usize::from(rng.cursor.wrapping_add(0))];
t6253 = (t6252 * 11.0_f32);
c6254 = (t6253 as u8).wrapping_shl(2).wrapping_sub(108);
t6255 = (axis[0] * 0.15000000596046448_f32);
t6256 = (axis[1] * 0.15000000596046448_f32);
t6257 = (axis[2] * 0.15000000596046448_f32);
t6258 = (t4639 * 0.15000000596046448_f32);
t6259 = (t4640 * 0.15000000596046448_f32);
t6260 = (t4636 * 0.15000000596046448_f32);
t6261 = (t4629 * 0.15000000596046448_f32);
t6262 = (t4630 * 0.15000000596046448_f32);
t6263 = (t4631 * 0.15000000596046448_f32);
t6264 = (t4629 * t6251);
t6265 = (t4630 * t6251);
t6266 = (t4631 * t6251);
t6267 = (axis[0] * -3.0_f32);
t6268 = (axis[1] * -3.0_f32);
t6269 = (axis[2] * -3.0_f32);
t6270 = (t6267 + origin[0]);
t6271 = (t6268 + t6248);
t6272 = (t6269 + origin[2]);
t6273 = (t6264 + t6270);
t6274 = (t6265 + t6271);
t6275 = (t6266 + t6272);
out.push(Primitive{kind,shape:"box".into(),color:c6254 as u32,points:vec![[t6273, t6274, t6275], [t6261, t6262, t6263], [t6258, t6259, t6260], [t6255, t6256, t6257]]});
rng.cursor = rng.cursor.wrapping_add(1);
t6276 = rng.table[usize::from(rng.cursor.wrapping_add(0))];
t6277 = (t6276 * 11.0_f32);
c6278 = (t6277 as u8).wrapping_shl(2).wrapping_sub(108);
t6279 = (axis[0] * 0.20000000298023224_f32);
t6280 = (axis[1] * 0.20000000298023224_f32);
t6281 = (axis[2] * 0.20000000298023224_f32);
t6282 = (t4639 * 0.4000000059604645_f32);
t6283 = (t4640 * 0.4000000059604645_f32);
t6284 = (t4636 * 0.4000000059604645_f32);
t6285 = (t4629 * 0.30000001192092896_f32);
t6286 = (t4630 * 0.30000001192092896_f32);
t6287 = (t4631 * 0.30000001192092896_f32);
t6288 = (t4629 * t6251);
t6289 = (t4630 * t6251);
t6290 = (t4631 * t6251);
t6291 = (axis[0] * -3.1000003814697266_f32);
t6292 = (axis[1] * -3.1000003814697266_f32);
t6293 = (axis[2] * -3.1000003814697266_f32);
t6294 = (t6291 + origin[0]);
t6295 = (t6292 + t6249);
t6296 = (t6293 + origin[2]);
t6297 = (t6288 + t6294);
t6298 = (t6289 + t6295);
t6299 = (t6290 + t6296);
out.push(Primitive{kind,shape:"box".into(),color:c6278 as u32,points:vec![[t6297, t6298, t6299], [t6285, t6286, t6287], [t6282, t6283, t6284], [t6279, t6280, t6281]]});
rng.cursor = rng.cursor.wrapping_add(1);
t6300 = rng.table[usize::from(rng.cursor.wrapping_add(0))];
t6301 = (t6300 * 11.0_f32);
c6302 = (t6301 as u8).wrapping_shl(2).wrapping_sub(108);
t6303 = (axis[0] * 0.4000000059604645_f32);
t6304 = (axis[1] * 0.4000000059604645_f32);
t6305 = (axis[2] * 0.4000000059604645_f32);
t6306 = (t4639 * 0.30000001192092896_f32);
t6307 = (t4640 * 0.30000001192092896_f32);
t6308 = (t4636 * 0.30000001192092896_f32);
t6309 = (t4629 * 0.5_f32);
t6310 = (t4630 * 0.5_f32);
t6311 = (t4631 * 0.5_f32);
t6312 = (t4629 * t6251);
t6313 = (t4630 * t6251);
t6314 = (t4631 * t6251);
t6315 = (axis[0] * -2.9000000953674316_f32);
t6316 = (axis[1] * -2.9000000953674316_f32);
t6317 = (axis[2] * -2.9000000953674316_f32);
t6318 = (t6315 + origin[0]);
t6319 = (t6316 + t6250);
t6320 = (t6317 + origin[2]);
t6321 = (t6312 + t6318);
t6322 = (t6313 + t6319);
t6323 = (t6314 + t6320);
out.push(Primitive{kind,shape:"box".into(),color:c6302 as u32,points:vec![[t6321, t6322, t6323], [t6309, t6310, t6311], [t6306, t6307, t6308], [t6303, t6304, t6305]]});
rng.cursor = rng.cursor.wrapping_add(1);
t6324 = rng.table[usize::from(rng.cursor.wrapping_add(0))];
t6325 = (t6324 * 0.800000011920929_f32);
t6326 = (t6325 + 0.800000011920929_f32);
t6327 = (t6326 + t6251);
t6251 = t6327;
}
t6328 = (t4612 + 1.0_f32);
t6329 = (t6328 + 4.650000095367432_f32);
t6330 = (t6329 * 0.5_f32);
t6331 = (axis[0] * 0.5_f32);
t6332 = (axis[1] * 0.5_f32);
t6333 = (axis[2] * 0.5_f32);
t6334 = (t4639 * t6330);
t6335 = (t4640 * t6330);
t6336 = (t4636 * t6330);
t6337 = (t4629 * 3.5_f32);
t6338 = (t4630 * 3.5_f32);
t6339 = (t4631 * 3.5_f32);
t6340 = (t4629 * 4.5_f32);
t6341 = (t4630 * 4.5_f32);
t6342 = (t4631 * 4.5_f32);
t6343 = (axis[0] * -4.300000190734863_f32);
t6344 = (axis[1] * -4.300000190734863_f32);
t6345 = (axis[2] * -4.300000190734863_f32);
t6346 = (t6343 + origin[0]);
t6347 = (t6344 + t6330);
t6348 = (t6345 + origin[2]);
t6349 = (t6340 + t6346);
t6350 = (t6341 + t6347);
t6351 = (t6342 + t6348);
out.push(Primitive{kind,shape:"box".into(),color:144,points:vec![[t6349, t6350, t6351], [t6337, t6338, t6339], [t6334, t6335, t6336], [t6331, t6332, t6333]]});
t6352 = (axis[0] * 0.5_f32);
t6353 = (axis[1] * 0.5_f32);
t6354 = (axis[2] * 0.5_f32);
t6355 = (t4639 * t6330);
t6356 = (t4640 * t6330);
t6357 = (t4636 * t6330);
t6358 = (t4629 * 3.5_f32);
t6359 = (t4630 * 3.5_f32);
t6360 = (t4631 * 3.5_f32);
t6361 = (t4629 * 4.5_f32);
t6362 = (t4630 * 4.5_f32);
t6363 = (t4631 * 4.5_f32);
t6364 = (axis[0] * -4.300000190734863_f32);
t6365 = (axis[1] * -4.300000190734863_f32);
t6366 = (axis[2] * -4.300000190734863_f32);
t6367 = (t6364 + origin[0]);
t6368 = (t6365 + t6330);
t6369 = (t6366 + origin[2]);
t6370 = (t6367 - t6361);
t6371 = (t6368 - t6362);
t6372 = (t6369 - t6363);
out.push(Primitive{kind,shape:"box".into(),color:144,points:vec![[t6370, t6371, t6372], [t6358, t6359, t6360], [t6355, t6356, t6357], [t6352, t6353, t6354]]});
t6373 = (t6330 * 2.0_f32);
t6374 = (axis[0] * 0.5_f32);
t6375 = (axis[1] * 0.5_f32);
t6376 = (axis[2] * 0.5_f32);
t6377 = (t4639 * 0.5_f32);
t6378 = (t4640 * 0.5_f32);
t6379 = (t4636 * 0.5_f32);
t6380 = (t4629 * 1.0_f32);
t6381 = (t4630 * 1.0_f32);
t6382 = (t4631 * 1.0_f32);
t6383 = (axis[0] * -4.300000190734863_f32);
t6384 = (axis[1] * -4.300000190734863_f32);
t6385 = (axis[2] * -4.300000190734863_f32);
t6386 = (t6373 - 0.5_f32);
t6387 = (t6383 + origin[0]);
t6388 = (t6384 + t6386);
t6389 = (t6385 + origin[2]);
out.push(Primitive{kind,shape:"box".into(),color:144,points:vec![[t6387, t6388, t6389], [t6380, t6381, t6382], [t6377, t6378, t6379], [t6374, t6375, t6376]]});
rng.cursor = rng.cursor.wrapping_add(1);
t6390 = rng.table[usize::from(rng.cursor.wrapping_add(0))];
t6391 = (t6390 * 0.800000011920929_f32);
t6392 = (t6391 - 7.5_f32);
t6393 = (t6373 + 0.949999988079071_f32);
t6394 = (t6373 + 0.4000000059604645_f32);
t6395 = (t6373 - 0.20000000298023224_f32);
t6396 = t6392;
while (7.5_f32 > t6396) {
rng.cursor = rng.cursor.wrapping_add(1);
t6397 = rng.table[usize::from(rng.cursor.wrapping_add(0))];
t6398 = (t6397 * 11.0_f32);
c6399 = (t6398 as u8).wrapping_shl(2).wrapping_sub(108);
t6400 = (axis[0] * 0.15000000596046448_f32);
t6401 = (axis[1] * 0.15000000596046448_f32);
t6402 = (axis[2] * 0.15000000596046448_f32);
t6403 = (t4639 * 0.15000000596046448_f32);
t6404 = (t4640 * 0.15000000596046448_f32);
t6405 = (t4636 * 0.15000000596046448_f32);
t6406 = (t4629 * 0.15000000596046448_f32);
t6407 = (t4630 * 0.15000000596046448_f32);
t6408 = (t4631 * 0.15000000596046448_f32);
t6409 = (t4629 * t6396);
t6410 = (t4630 * t6396);
t6411 = (t4631 * t6396);
t6412 = (axis[0] * -4.0_f32);
t6413 = (axis[1] * -4.0_f32);
t6414 = (axis[2] * -4.0_f32);
t6415 = (t6412 + origin[0]);
t6416 = (t6413 + t6393);
t6417 = (t6414 + origin[2]);
t6418 = (t6409 + t6415);
t6419 = (t6410 + t6416);
t6420 = (t6411 + t6417);
out.push(Primitive{kind,shape:"box".into(),color:c6399 as u32,points:vec![[t6418, t6419, t6420], [t6406, t6407, t6408], [t6403, t6404, t6405], [t6400, t6401, t6402]]});
rng.cursor = rng.cursor.wrapping_add(1);
t6421 = rng.table[usize::from(rng.cursor.wrapping_add(0))];
t6422 = (t6421 * 11.0_f32);
c6423 = (t6422 as u8).wrapping_shl(2).wrapping_sub(108);
t6424 = (axis[0] * 0.20000000298023224_f32);
t6425 = (axis[1] * 0.20000000298023224_f32);
t6426 = (axis[2] * 0.20000000298023224_f32);
t6427 = (t4639 * 0.4000000059604645_f32);
t6428 = (t4640 * 0.4000000059604645_f32);
t6429 = (t4636 * 0.4000000059604645_f32);
t6430 = (t4629 * 0.30000001192092896_f32);
t6431 = (t4630 * 0.30000001192092896_f32);
t6432 = (t4631 * 0.30000001192092896_f32);
t6433 = (t4629 * t6396);
t6434 = (t4630 * t6396);
t6435 = (t4631 * t6396);
t6436 = (axis[0] * -4.100000381469727_f32);
t6437 = (axis[1] * -4.100000381469727_f32);
t6438 = (axis[2] * -4.100000381469727_f32);
t6439 = (t6436 + origin[0]);
t6440 = (t6437 + t6394);
t6441 = (t6438 + origin[2]);
t6442 = (t6433 + t6439);
t6443 = (t6434 + t6440);
t6444 = (t6435 + t6441);
out.push(Primitive{kind,shape:"box".into(),color:c6423 as u32,points:vec![[t6442, t6443, t6444], [t6430, t6431, t6432], [t6427, t6428, t6429], [t6424, t6425, t6426]]});
rng.cursor = rng.cursor.wrapping_add(1);
t6445 = rng.table[usize::from(rng.cursor.wrapping_add(0))];
t6446 = (t6445 * 11.0_f32);
c6447 = (t6446 as u8).wrapping_shl(2).wrapping_sub(108);
t6448 = (axis[0] * 0.4000000059604645_f32);
t6449 = (axis[1] * 0.4000000059604645_f32);
t6450 = (axis[2] * 0.4000000059604645_f32);
t6451 = (t4639 * 0.30000001192092896_f32);
t6452 = (t4640 * 0.30000001192092896_f32);
t6453 = (t4636 * 0.30000001192092896_f32);
t6454 = (t4629 * 0.5_f32);
t6455 = (t4630 * 0.5_f32);
t6456 = (t4631 * 0.5_f32);
t6457 = (t4629 * t6396);
t6458 = (t4630 * t6396);
t6459 = (t4631 * t6396);
t6460 = (axis[0] * -3.9000000953674316_f32);
t6461 = (axis[1] * -3.9000000953674316_f32);
t6462 = (axis[2] * -3.9000000953674316_f32);
t6463 = (t6460 + origin[0]);
t6464 = (t6461 + t6395);
t6465 = (t6462 + origin[2]);
t6466 = (t6457 + t6463);
t6467 = (t6458 + t6464);
t6468 = (t6459 + t6465);
out.push(Primitive{kind,shape:"box".into(),color:c6447 as u32,points:vec![[t6466, t6467, t6468], [t6454, t6455, t6456], [t6451, t6452, t6453], [t6448, t6449, t6450]]});
rng.cursor = rng.cursor.wrapping_add(1);
t6469 = rng.table[usize::from(rng.cursor.wrapping_add(0))];
t6470 = (t6469 * 0.800000011920929_f32);
t6471 = (t6470 + 0.800000011920929_f32);
t6472 = (t6471 + t6396);
t6396 = t6472;
}
}

pub fn kind_15(
    kind: u8,
    terrain: &Terrain,
    origin: V3,
    axis: V3,
    water: f32,
    rng: &mut RandomState,
    out: &mut Vec<Primitive>,
) {
    let mut t6473: f32 = 0.0;
    let mut t6475: f32 = 0.0;
    let mut t6476: f32 = 0.0;
    let mut t6478: f32 = 0.0;
    let mut t6479: f32 = 0.0;
    let mut t6481: f32 = 0.0;
    let mut t6482: f32 = 0.0;
    let mut t6484: f32 = 0.0;
    let mut t6485: f32 = 0.0;
    let mut t6486: f32 = 0.0;
    let mut t6487: bool = false;
    let mut t6488: f32 = 0.0;
    let mut t6489: f32 = 0.0;
    let mut t6490: bool = false;
    let mut t6491: f32 = 0.0;
    let mut t6492: f32 = 0.0;
    let mut t6494: f32 = 0.0;
    let mut t6495: f32 = 0.0;
    let mut t6496: f32 = 0.0;
    let mut t6497: f32 = 0.0;
    let mut t6498: f32 = 0.0;
    let mut t6499: f32 = 0.0;
    let mut t6500: f32 = 0.0;
    let mut t6501: f32 = 0.0;
    let mut t6502: f32 = 0.0;
    let mut t6503: f32 = 0.0;
    let mut t6504: f32 = 0.0;
    let mut t6505: f32 = 0.0;
    let mut t6506: f32 = 0.0;
    let mut t6507: f32 = 0.0;
    let mut t6508: f32 = 0.0;
    let mut t6509: f32 = 0.0;
    let mut t6510: f32 = 0.0;
    let mut t6511: f32 = 0.0;
    let mut t6512: f32 = 0.0;
    let mut t6513: f32 = 0.0;
    let mut t6514: f32 = 0.0;
    let mut t6515: f32 = 0.0;
    let mut t6516: f32 = 0.0;
    let mut t6517: f32 = 0.0;
    let mut t6518: f32 = 0.0;
    let mut t6519: f32 = 0.0;
    let mut t6520: f32 = 0.0;
    let mut t6521: f32 = 0.0;
    let mut t6522: f32 = 0.0;
    let mut t6523: f32 = 0.0;
    let mut t6524: f32 = 0.0;
    let mut t6525: f32 = 0.0;
    let mut t6526: f32 = 0.0;
    let mut t6527: f32 = 0.0;
    let mut t6528: f32 = 0.0;
    let mut t6529: f32 = 0.0;
    let mut t6530: f32 = 0.0;
    let mut t6531: f32 = 0.0;
    let mut t6532: f32 = 0.0;
    let mut t6533: f32 = 0.0;
    let mut t6534: f32 = 0.0;
    let mut t6535: f32 = 0.0;
    let mut t6536: f32 = 0.0;
    let mut t6538: f32 = 0.0;
    let mut t6539: f32 = 0.0;
    let mut t6541: f32 = 0.0;
    let mut t6542: f32 = 0.0;
    let mut t6544: f32 = 0.0;
    let mut t6545: f32 = 0.0;
    let mut t6547: f32 = 0.0;
    let mut t6548: f32 = 0.0;
    let mut t6550: f32 = 0.0;
    let mut t6551: f32 = 0.0;
    let mut t6553: f32 = 0.0;
    let mut t6554: f32 = 0.0;
    let mut t6556: f32 = 0.0;
    let mut t6557: f32 = 0.0;
    let mut t6559: f32 = 0.0;
    let mut t6560: f32 = 0.0;
    let mut t6562: f32 = 0.0;
    let mut t6563: f32 = 0.0;
    let mut t6565: f32 = 0.0;
    let mut t6566: f32 = 0.0;
    let mut t6568: f32 = 0.0;
    let mut t6569: f32 = 0.0;
    let mut t6571: f32 = 0.0;
    let mut t6572: f32 = 0.0;
    let mut t6574: f32 = 0.0;
    let mut t6575: f32 = 0.0;
    let mut t6577: f32 = 0.0;
    let mut t6578: f32 = 0.0;
    let mut t6580: f32 = 0.0;
    let mut t6581: f32 = 0.0;
    let mut t6583: f32 = 0.0;
    let mut t6584: f32 = 0.0;
    let mut t6586: f32 = 0.0;
    let mut t6587: f32 = 0.0;
    let mut t6589: f32 = 0.0;
    let mut t6590: f32 = 0.0;
    let mut t6592: f32 = 0.0;
    let mut t6593: f32 = 0.0;
    let mut t6595: f32 = 0.0;
    let mut t6596: f32 = 0.0;
    let mut t6598: f32 = 0.0;
    let mut t6599: f32 = 0.0;
    let mut t6601: f32 = 0.0;
    let mut t6602: f32 = 0.0;
    let mut t6604: f32 = 0.0;
    let mut t6605: f32 = 0.0;
    let mut t6607: f32 = 0.0;
    let mut t6608: f32 = 0.0;
    let mut t6609: f32 = 0.0;
    let mut t6610: f32 = 0.0;
    let mut t6611: f32 = 0.0;
    let mut t6612: f32 = 0.0;
    let mut t6613: f32 = 0.0;
    let mut t6614: f32 = 0.0;
    let mut t6615: f32 = 0.0;
    let mut t6616: f32 = 0.0;
    let mut t6617: bool = false;
    let mut t6642: f32 = 0.0;
    let mut t6643: f32 = 0.0;
    let mut t6644: f32 = 0.0;
    let mut t6645: f32 = 0.0;
    let mut t6646: f32 = 0.0;
    let mut t6647: f32 = 0.0;
    let mut t6648: f32 = 0.0;
    let mut t6649: f32 = 0.0;
    let mut t6650: f32 = 0.0;
    let mut t6651: bool = false;
    let mut t6676: f32 = 0.0;
    let mut t6677: f32 = 0.0;
    let mut t6678: f32 = 0.0;
    let mut t6679: f32 = 0.0;
    let mut t6680: f32 = 0.0;
    let mut t6681: f32 = 0.0;
    let mut t6682: f32 = 0.0;
    let mut t6683: f32 = 0.0;
    let mut t6684: f32 = 0.0;
    let mut t6685: bool = false;
    let mut t6710: f32 = 0.0;
    let mut t6711: f32 = 0.0;
    let mut t6712: f32 = 0.0;
    let mut t6713: f32 = 0.0;
    let mut t6714: f32 = 0.0;
    let mut t6715: f32 = 0.0;
    let mut t6716: f32 = 0.0;
    let mut t6717: f32 = 0.0;
    let mut t6718: f32 = 0.0;
    let mut t6719: bool = false;
    let mut t6744: f32 = 0.0;
    let mut t6745: f32 = 0.0;
    let mut t6746: f32 = 0.0;
    let mut t6747: f32 = 0.0;
    let mut t6748: f32 = 0.0;
    let mut t6749: f32 = 0.0;
    let mut t6750: f32 = 0.0;
    let mut t6751: f32 = 0.0;
    let mut t6752: f32 = 0.0;
    let mut t6753: bool = false;
    let mut t6778: f32 = 0.0;
    let mut t6779: f32 = 0.0;
    let mut t6780: f32 = 0.0;
    let mut t6781: f32 = 0.0;
    let mut t6782: f32 = 0.0;
    let mut t6783: f32 = 0.0;
    let mut t6784: f32 = 0.0;
    let mut t6785: f32 = 0.0;
    let mut t6786: f32 = 0.0;
    let mut t6787: bool = false;
    let mut t6812: f32 = 0.0;
    let mut t6813: f32 = 0.0;
    let mut t6814: f32 = 0.0;
    let mut t6815: f32 = 0.0;
    let mut t6816: f32 = 0.0;
    let mut t6817: f32 = 0.0;
    let mut t6818: f32 = 0.0;
    let mut t6819: f32 = 0.0;
    let mut t6820: f32 = 0.0;
    let mut t6821: f32 = 0.0;
    let mut t6822: f32 = 0.0;
    let mut t6823: f32 = 0.0;
    let mut t6824: f32 = 0.0;
    let mut t6825: f32 = 0.0;
    let mut t6826: f32 = 0.0;
    let mut t6827: f32 = 0.0;
    let mut t6828: f32 = 0.0;
    let mut t6829: f32 = 0.0;
    let mut t6830: f32 = 0.0;
    let mut t6831: f32 = 0.0;
    let mut t6832: f32 = 0.0;
    let mut t6833: f32 = 0.0;
    let mut t6834: f32 = 0.0;
    let mut t6835: f32 = 0.0;
    let mut t6836: f32 = 0.0;
    let mut t6837: f32 = 0.0;
    let mut t6838: f32 = 0.0;
    let mut t6839: f32 = 0.0;
    let mut t6840: f32 = 0.0;
    let mut t6841: f32 = 0.0;
    let mut t6842: f32 = 0.0;
    let mut t6843: f32 = 0.0;
    let mut t6844: f32 = 0.0;
    let mut t6845: f32 = 0.0;
    let mut t6846: f32 = 0.0;
    let mut t6847: f32 = 0.0;
    let mut t6848: f32 = 0.0;
    let mut t6849: f32 = 0.0;
    let mut t6850: f32 = 0.0;
    let mut t6851: f32 = 0.0;
    let mut t6852: f32 = 0.0;
    let mut t6853: f32 = 0.0;
    let mut t6854: f32 = 0.0;
    let mut t6855: f32 = 0.0;
    let mut t6856: f32 = 0.0;
    let mut t6857: f32 = 0.0;
    let mut t6858: f32 = 0.0;
    let mut t6859: f32 = 0.0;
    let mut t6860: f32 = 0.0;
    let mut t6861: f32 = 0.0;
    let mut t6862: f32 = 0.0;
    let mut t6863: f32 = 0.0;
    let mut t6864: f32 = 0.0;
    let mut t6865: f32 = 0.0;
    let mut t6866: f32 = 0.0;
    let mut t6867: f32 = 0.0;
    let mut t6868: f32 = 0.0;
    let mut t6869: f32 = 0.0;
    let mut t6870: f32 = 0.0;
    let mut t6871: f32 = 0.0;
    let mut t6872: f32 = 0.0;
    let mut t6873: f32 = 0.0;
    let mut t6874: f32 = 0.0;
    let mut t6875: f32 = 0.0;
    let mut t6876: f32 = 0.0;
    let mut t6877: f32 = 0.0;
    let mut t6878: f32 = 0.0;
    let mut t6879: f32 = 0.0;
    let mut t6880: f32 = 0.0;
    let mut t6881: f32 = 0.0;
    let mut t6882: f32 = 0.0;
    let mut t6883: f32 = 0.0;
    let mut t6884: f32 = 0.0;
    let mut t6885: f32 = 0.0;
    let mut t6886: f32 = 0.0;
    let mut t6887: f32 = 0.0;
    let mut t6888: f32 = 0.0;
    let mut t6889: f32 = 0.0;
    let mut t6890: f32 = 0.0;
    let mut t6891: f32 = 0.0;
    let mut t6892: f32 = 0.0;
    let mut t6893: f32 = 0.0;
    let mut t6894: f32 = 0.0;
    let mut t6895: f32 = 0.0;
    let mut t6896: f32 = 0.0;
    let mut t6897: f32 = 0.0;
    let mut t6898: f32 = 0.0;
    let mut t6899: f32 = 0.0;
    let mut t6900: f32 = 0.0;
    let mut t6901: f32 = 0.0;
    let mut t6902: f32 = 0.0;
    let mut t6903: f32 = 0.0;
    let mut t6904: f32 = 0.0;
    let mut t6905: f32 = 0.0;
    let mut t6906: f32 = 0.0;
    let mut t6907: f32 = 0.0;
    let mut t6908: f32 = 0.0;
    let mut t6909: f32 = 0.0;
    let mut t6910: f32 = 0.0;
    let mut t6911: f32 = 0.0;
    let mut t6912: f32 = 0.0;
    let mut t6913: f32 = 0.0;
    let mut t6914: f32 = 0.0;
    let mut t6915: f32 = 0.0;
    let mut t6916: f32 = 0.0;
    let mut t6917: f32 = 0.0;
    let mut t6918: f32 = 0.0;
    let mut t6919: f32 = 0.0;
    let mut t6920: f32 = 0.0;
    let mut t6921: f32 = 0.0;
    let mut t6922: f32 = 0.0;
    let mut t6923: f32 = 0.0;
    let mut t6924: f32 = 0.0;
    let mut t6925: f32 = 0.0;
    let mut t6926: f32 = 0.0;
    let mut t6927: f32 = 0.0;
    let mut t6928: f32 = 0.0;
    let mut t6929: f32 = 0.0;
    let mut t6930: f32 = 0.0;
    let mut t6931: f32 = 0.0;
    let mut t6932: f32 = 0.0;
    let mut t6933: f32 = 0.0;
    let mut t6934: f32 = 0.0;
    let mut t6935: f32 = 0.0;
    let mut t6936: f32 = 0.0;
    let mut t6937: f32 = 0.0;
    let mut t6938: f32 = 0.0;
    let mut t6939: f32 = 0.0;
    let mut t6940: f32 = 0.0;
    let mut t6941: f32 = 0.0;
    let mut t6942: f32 = 0.0;
    let mut t6943: f32 = 0.0;
    let mut t6944: f32 = 0.0;
    let mut t6945: f32 = 0.0;
    let mut t6946: f32 = 0.0;
    let mut t6947: f32 = 0.0;
    let mut t6948: f32 = 0.0;
    let mut t6949: f32 = 0.0;
    let mut t6950: f32 = 0.0;
    let mut t6951: f32 = 0.0;
    let mut t6952: f32 = 0.0;
    let mut t6953: f32 = 0.0;
    let mut t6954: f32 = 0.0;
    let mut t6955: f32 = 0.0;
    let mut t6956: f32 = 0.0;
    let mut t6957: f32 = 0.0;
    let mut t6958: f32 = 0.0;
    let mut t6959: f32 = 0.0;
    let mut t6960: f32 = 0.0;
    let mut t6961: f32 = 0.0;
    let mut t6962: f32 = 0.0;
    let mut t6963: f32 = 0.0;
    let mut t6964: f32 = 0.0;
    let mut t6965: f32 = 0.0;
    let mut t6966: f32 = 0.0;
    let mut t6967: f32 = 0.0;
    let mut t6968: f32 = 0.0;
    let mut t6969: f32 = 0.0;
    let mut t6970: f32 = 0.0;
    let mut t6971: f32 = 0.0;
    let mut t6972: f32 = 0.0;
    let mut t6973: f32 = 0.0;
    let mut t6974: f32 = 0.0;
    let mut t6975: f32 = 0.0;
    let mut t6976: f32 = 0.0;
    let mut t6977: f32 = 0.0;
    let mut t6978: f32 = 0.0;
    let mut t6979: f32 = 0.0;
    let mut t6980: f32 = 0.0;
    let mut t6981: f32 = 0.0;
    let mut t6982: f32 = 0.0;
    let mut t6983: f32 = 0.0;
    let mut t6984: f32 = 0.0;
    let mut t6985: f32 = 0.0;
    let mut t6986: f32 = 0.0;
    let mut t6987: f32 = 0.0;
    let mut t6988: f32 = 0.0;
    let mut t6989: f32 = 0.0;
    let mut t6990: f32 = 0.0;
    let mut t6991: f32 = 0.0;
    let mut t6992: f32 = 0.0;
    let mut t6993: f32 = 0.0;
    let mut t6994: f32 = 0.0;
    let mut t6995: f32 = 0.0;
    let mut t6996: f32 = 0.0;
    let mut t6997: bool = false;
    let mut t7018: f32 = 0.0;
    let mut t7019: f32 = 0.0;
    let mut t7020: f32 = 0.0;
    let mut t7021: f32 = 0.0;
    let mut t7022: f32 = 0.0;
    let mut t7023: bool = false;
    let mut t7044: f32 = 0.0;
    let mut t7045: f32 = 0.0;
    let mut t7046: f32 = 0.0;
    let mut t7047: f32 = 0.0;
    let mut t7048: f32 = 0.0;
    let mut t7049: bool = false;
    let mut t7070: f32 = 0.0;
    let mut t7071: f32 = 0.0;
    let mut t7072: f32 = 0.0;
    let mut t7073: f32 = 0.0;
    let mut t7074: f32 = 0.0;
    let mut t7075: bool = false;
    let mut t7096: f32 = 0.0;
    let mut t7097: f32 = 0.0;
    let mut t7098: f32 = 0.0;
    let mut t7099: f32 = 0.0;
    let mut t7100: f32 = 0.0;
    let mut t7101: bool = false;
    let mut t7123: f32 = 0.0;
    let mut t7124: f32 = 0.0;
    let mut t7125: f32 = 0.0;
    let mut t7126: f32 = 0.0;
    let mut t7127: f32 = 0.0;
    let mut t7128: bool = false;
    let mut t7149: f32 = 0.0;
    let mut t7150: f32 = 0.0;
    let mut t7151: f32 = 0.0;
    let mut t7152: f32 = 0.0;
    let mut t7153: f32 = 0.0;
    let mut t7154: bool = false;
    let mut t7175: f32 = 0.0;
    let mut t7176: f32 = 0.0;
    let mut t7177: f32 = 0.0;
    let mut t7178: f32 = 0.0;
    let mut t7179: f32 = 0.0;
    let mut t7180: bool = false;
    let mut t7201: f32 = 0.0;
    let mut t7202: f32 = 0.0;
    let mut t7203: f32 = 0.0;
    let mut t7204: f32 = 0.0;
    let mut t7205: f32 = 0.0;
    let mut t7206: bool = false;
    let mut t7227: f32 = 0.0;
    let mut t7228: f32 = 0.0;
    let mut t7229: f32 = 0.0;
    let mut t7230: f32 = 0.0;
    let mut t7231: f32 = 0.0;
    let mut t7232: bool = false;
    let mut t7255: f32 = 0.0;
    let mut t7256: f32 = 0.0;
    let mut t7257: f32 = 0.0;
    let mut t7258: f32 = 0.0;
    let mut t7259: f32 = 0.0;
    let mut t7260: f32 = 0.0;
    let mut t7261: f32 = 0.0;
    let mut t7262: f32 = 0.0;
    let mut t7263: f32 = 0.0;
    let mut t7264: f32 = 0.0;
    let mut t7265: f32 = 0.0;
    let mut t7266: f32 = 0.0;
    let mut t7267: f32 = 0.0;
    let mut t7268: f32 = 0.0;
    let mut t7269: f32 = 0.0;
    let mut t7270: f32 = 0.0;
    let mut t7271: f32 = 0.0;
    let mut t7272: f32 = 0.0;
    let mut t7273: f32 = 0.0;
    let mut t7274: f32 = 0.0;
    let mut t7275: f32 = 0.0;
    let mut t7276: f32 = 0.0;
    let mut t7277: f32 = 0.0;
    let mut t7278: f32 = 0.0;
    let mut t7279: f32 = 0.0;
    let mut t7280: f32 = 0.0;
    let mut t7281: f32 = 0.0;
    let mut t7282: f32 = 0.0;
    let mut t7283: f32 = 0.0;
    let mut t7284: f32 = 0.0;
    let mut t7285: f32 = 0.0;
    let mut t7286: f32 = 0.0;
    let mut t7287: f32 = 0.0;
    let mut t7288: f32 = 0.0;
    let mut t7289: f32 = 0.0;
    let mut t7290: f32 = 0.0;
    let mut t7291: f32 = 0.0;
    let mut t7292: f32 = 0.0;
    let mut t7293: f32 = 0.0;
    let mut t7294: f32 = 0.0;
    let mut t7295: f32 = 0.0;
    let mut t7296: f32 = 0.0;
    let mut t7297: f32 = 0.0;
    let mut t7298: f32 = 0.0;
    let mut t7299: f32 = 0.0;
    let mut t7300: f32 = 0.0;
    let mut t7301: f32 = 0.0;
    let mut t7302: f32 = 0.0;
    let mut t7303: f32 = 0.0;
    let mut t7304: f32 = 0.0;
    let mut t7305: f32 = 0.0;
    let mut t7306: f32 = 0.0;
    let mut t7307: f32 = 0.0;
    let mut t7308: f32 = 0.0;
    let mut t7309: f32 = 0.0;
    let mut t7310: f32 = 0.0;
    let mut t7311: f32 = 0.0;
    let mut t7312: f32 = 0.0;
    let mut t7313: f32 = 0.0;
    let mut t7314: f32 = 0.0;
    let mut t7315: f32 = 0.0;
    let mut t7316: f32 = 0.0;
    let mut t7317: f32 = 0.0;
    let mut t7318: f32 = 0.0;
    let mut t7319: f32 = 0.0;
    let mut t7320: f32 = 0.0;
    let mut t7321: f32 = 0.0;
    let mut t7322: f32 = 0.0;
    let mut t7323: f32 = 0.0;
    let mut t7324: f32 = 0.0;
    let mut t7325: f32 = 0.0;
    let mut t7326: f32 = 0.0;
    let mut t7327: f32 = 0.0;
    let mut t7328: f32 = 0.0;
    let mut t7329: f32 = 0.0;
    let mut t7330: f32 = 0.0;
    let mut t7331: f32 = 0.0;
    let mut t7332: f32 = 0.0;
    let mut t7333: f32 = 0.0;
    let mut t7334: f32 = 0.0;
    let mut t7335: f32 = 0.0;
    let mut t7336: f32 = 0.0;
    let mut t7337: f32 = 0.0;
    let mut t7338: f32 = 0.0;
    let mut t7339: f32 = 0.0;
    let mut t7340: f32 = 0.0;
    let mut t7341: f32 = 0.0;
    let mut t7342: f32 = 0.0;
    let mut t7343: f32 = 0.0;
    let mut t7344: f32 = 0.0;
    let mut t7345: f32 = 0.0;
    let mut t7346: f32 = 0.0;
    let mut t7347: f32 = 0.0;
    let mut t7348: f32 = 0.0;
    let mut t7349: f32 = 0.0;
    let mut t7350: f32 = 0.0;
    let mut t7351: f32 = 0.0;
    let mut t7352: f32 = 0.0;
    let mut t7353: f32 = 0.0;
    let mut t7354: f32 = 0.0;
    let mut t7355: f32 = 0.0;
    let mut t7356: f32 = 0.0;
    let mut t7357: f32 = 0.0;
    let mut t7358: f32 = 0.0;
    let mut t7359: f32 = 0.0;
    let mut t7360: f32 = 0.0;
    let mut t7361: f32 = 0.0;
    let mut t7362: f32 = 0.0;
    let mut t7363: f32 = 0.0;
    let mut t7364: f32 = 0.0;
    let mut t7365: f32 = 0.0;
    let mut t7366: f32 = 0.0;
    let mut t7367: f32 = 0.0;
    let mut t7368: f32 = 0.0;
    let mut t7369: f32 = 0.0;
    let mut t7370: f32 = 0.0;
    let mut t7371: f32 = 0.0;
    let mut t7372: f32 = 0.0;
    let mut t7373: f32 = 0.0;
    let mut t7374: f32 = 0.0;
    let mut t7375: f32 = 0.0;
    let mut t7376: f32 = 0.0;
    let mut t7377: f32 = 0.0;
    let mut t7378: f32 = 0.0;
    let mut t7379: f32 = 0.0;
    let mut t7380: f32 = 0.0;
    let mut t7381: f32 = 0.0;
    let mut t7382: f32 = 0.0;
    let mut t7383: f32 = 0.0;
    let mut t7384: f32 = 0.0;
    let mut t7385: f32 = 0.0;
    let mut t7386: f32 = 0.0;
    let mut t7387: f32 = 0.0;
    let mut t7388: f32 = 0.0;
    let mut t7389: f32 = 0.0;
    let mut t7390: f32 = 0.0;
    let mut t7391: f32 = 0.0;
    let mut t7392: f32 = 0.0;
    let mut t7393: f32 = 0.0;
    let mut t7394: f32 = 0.0;
    let mut t7395: f32 = 0.0;
    let mut t7396: f32 = 0.0;
    let mut t7397: f32 = 0.0;
    let mut t7398: f32 = 0.0;
    let mut t7399: f32 = 0.0;
    let mut t7400: f32 = 0.0;
    let mut t7401: f32 = 0.0;
    let mut t7402: f32 = 0.0;
    let mut t7403: f32 = 0.0;
    let mut t7404: f32 = 0.0;
    let mut t7405: f32 = 0.0;
    let mut t7406: f32 = 0.0;
    let mut t7407: f32 = 0.0;
    let mut t7408: f32 = 0.0;
    let mut t7409: f32 = 0.0;
    let mut t7410: f32 = 0.0;
    let mut t7411: f32 = 0.0;
    let mut t7412: f32 = 0.0;
    let mut t7413: f32 = 0.0;
    let mut t7414: f32 = 0.0;
    let mut t7415: f32 = 0.0;
    let mut t7416: f32 = 0.0;
    let mut t7417: f32 = 0.0;
    let mut t7418: f32 = 0.0;
    let mut t7419: f32 = 0.0;
    let mut t7420: f32 = 0.0;
    let mut t7421: f32 = 0.0;
    let mut t7422: f32 = 0.0;
    let mut t7423: f32 = 0.0;
    let mut t7424: f32 = 0.0;
    let mut t7425: f32 = 0.0;
    let mut t7426: f32 = 0.0;
    let mut t7427: f32 = 0.0;
    let mut t7428: f32 = 0.0;
    let mut t7429: f32 = 0.0;
    let mut t7430: f32 = 0.0;
    let mut t7431: f32 = 0.0;
    let mut t7432: f32 = 0.0;
    let mut t7433: f32 = 0.0;
    let mut t7434: f32 = 0.0;
    let mut t7435: f32 = 0.0;
    let mut t7436: f32 = 0.0;
    let mut t7437: f32 = 0.0;
    let mut t7438: f32 = 0.0;
    let mut t7439: f32 = 0.0;
    let mut t7440: f32 = 0.0;
    let mut t7441: f32 = 0.0;
    let mut t7442: f32 = 0.0;
    let mut t7443: f32 = 0.0;
    let mut t7444: f32 = 0.0;
    let mut t7445: f32 = 0.0;
    let mut t7446: f32 = 0.0;
    let mut t7447: f32 = 0.0;
    let mut t7448: f32 = 0.0;
    let mut t7449: f32 = 0.0;
    let mut t7450: f32 = 0.0;
    let mut t7451: f32 = 0.0;
    let mut t7452: f32 = 0.0;
    let mut t7453: f32 = 0.0;
    let mut t7454: f32 = 0.0;
    let mut t7455: f32 = 0.0;
    let mut t7456: f32 = 0.0;
    let mut t7457: f32 = 0.0;
    let mut t7458: f32 = 0.0;
    let mut t7459: f32 = 0.0;
    let mut t7460: f32 = 0.0;
    let mut t7461: f32 = 0.0;
    let mut t7462: f32 = 0.0;
    let mut t7463: f32 = 0.0;
    let mut t7464: f32 = 0.0;
    let mut t7465: f32 = 0.0;
    let mut t7466: f32 = 0.0;
    let mut t7467: f32 = 0.0;
    let mut t7468: f32 = 0.0;
    let mut t7469: f32 = 0.0;
    let mut t7470: f32 = 0.0;
    let mut t7471: f32 = 0.0;
    let mut t7472: f32 = 0.0;
    let mut t7473: f32 = 0.0;
    let mut t7474: f32 = 0.0;
    let mut t7475: f32 = 0.0;
    let mut t7476: f32 = 0.0;
    let mut t7477: f32 = 0.0;
    let mut t7478: f32 = 0.0;
    let mut t7479: f32 = 0.0;
    let mut t7480: f32 = 0.0;
    let mut t7481: f32 = 0.0;
    let mut t7482: f32 = 0.0;
    let mut t7483: f32 = 0.0;
    let mut t7484: f32 = 0.0;
    let mut t7485: f32 = 0.0;
    let mut t7486: f32 = 0.0;
    let mut t7487: f32 = 0.0;
    let mut t7488: f32 = 0.0;
    let mut t7489: f32 = 0.0;
    let mut t7490: f32 = 0.0;
    let mut t7491: f32 = 0.0;
    let mut t7492: f32 = 0.0;
    let mut t7493: f32 = 0.0;
    let mut t7494: f32 = 0.0;
    let mut t7495: f32 = 0.0;
    let mut t7496: f32 = 0.0;
    let mut t7497: f32 = 0.0;
    let mut t7498: f32 = 0.0;
    let mut t7499: f32 = 0.0;
    let mut t7500: f32 = 0.0;
    let mut t7501: f32 = 0.0;
    let mut t7502: f32 = 0.0;
    let mut t7503: f32 = 0.0;
    let mut t7504: f32 = 0.0;
    let mut t7505: f32 = 0.0;
    let mut t7506: f32 = 0.0;
    let mut t7507: f32 = 0.0;
    let mut t7508: f32 = 0.0;
    let mut t7509: f32 = 0.0;
    let mut t7510: f32 = 0.0;
    let mut t7511: f32 = 0.0;
    let mut t7512: f32 = 0.0;
    let mut t7513: f32 = 0.0;
    let mut t7514: f32 = 0.0;
    let mut t7515: f32 = 0.0;
    let mut t7516: f32 = 0.0;
    let mut t7517: f32 = 0.0;
    let mut t7518: bool = false;
    let mut t7539: f32 = 0.0;
    let mut t7540: f32 = 0.0;
    let mut t7541: f32 = 0.0;
    let mut t7542: f32 = 0.0;
    let mut t7543: f32 = 0.0;
    let mut t7544: bool = false;
    let mut t7565: f32 = 0.0;
    let mut t7566: f32 = 0.0;
    let mut t7567: f32 = 0.0;
    let mut t7568: f32 = 0.0;
    let mut t7569: f32 = 0.0;
    let mut t7570: bool = false;
    let mut t7591: f32 = 0.0;
    let mut t7592: f32 = 0.0;
    let mut t7593: f32 = 0.0;
    let mut t7594: f32 = 0.0;
    let mut t7595: f32 = 0.0;
    let mut t7596: bool = false;
    let mut t7617: f32 = 0.0;
    let mut t7618: f32 = 0.0;
    let mut t7619: f32 = 0.0;
    let mut t7620: f32 = 0.0;
    let mut t7621: f32 = 0.0;
    let mut t7622: bool = false;
    let mut t7644: f32 = 0.0;
    let mut t7645: f32 = 0.0;
    let mut t7646: f32 = 0.0;
    let mut t7647: f32 = 0.0;
    let mut t7648: f32 = 0.0;
    let mut t7649: bool = false;
    let mut t7670: f32 = 0.0;
    let mut t7671: f32 = 0.0;
    let mut t7672: f32 = 0.0;
    let mut t7673: f32 = 0.0;
    let mut t7674: f32 = 0.0;
    let mut t7675: bool = false;
    let mut t7696: f32 = 0.0;
    let mut t7697: f32 = 0.0;
    let mut t7698: f32 = 0.0;
    let mut t7699: f32 = 0.0;
    let mut t7700: f32 = 0.0;
    let mut t7701: bool = false;
    t6473 = (axis[0] * 4.0_f32);
    t6475 = (axis[2] * 4.0_f32);
    t6476 = (t6473 + origin[0]);
    t6478 = (t6475 + origin[2]);
    t6479 = (axis[0] * 4.0_f32);
    t6481 = (axis[2] * 4.0_f32);
    t6482 = (origin[0] - t6479);
    t6484 = (origin[2] - t6481);
    t6485 = terrain.height(t6476, t6478);
    t6486 = terrain.height(t6482, t6484);
    t6487 = !(water > t6485);
    if t6487 {
    } else {
    }
    t6488 = if t6487 { t6485 } else { water };
    t6489 = if t6487 { t6485 } else { water };
    t6490 = !(water > t6486);
    if t6490 {
    } else {
    }
    t6491 = if t6490 { t6486 } else { water };
    t6492 = if t6490 { t6486 } else { water };
    t6494 = (t6489 - t6492);
    t6495 = (t6494 * 0.125_f32);
    t6496 = (t6495 * t6495);
    t6497 = (axis[0] * axis[0]);
    t6498 = (axis[2] * axis[2]);
    t6499 = (t6496 + t6497);
    t6500 = (t6499 + t6498);
    t6501 = sqrt(t6500);
    t6502 = (t6501 + 0.0010000000474974513_f32);
    t6503 = (axis[0] / t6502);
    t6504 = (t6495 / t6502);
    t6505 = (axis[2] / t6502);
    t6506 = (t6491 + t6488);
    t6507 = (t6506 * 0.5_f32);
    t6508 = (t6503 * 1.0_f32);
    t6509 = (t6504 * 0.0_f32);
    t6510 = (0.0_f32 * t6503);
    t6511 = (0.0_f32 * t6504);
    t6512 = (t6509 - t6508);
    t6513 = (t6505 * 1.0_f32);
    t6514 = (t6505 * 0.0_f32);
    t6515 = (t6513 - t6511);
    t6516 = (t6510 - t6514);
    t6517 = (t6515 * t6515);
    t6518 = (t6516 * t6516);
    t6519 = (t6518 + t6517);
    t6520 = (t6512 * t6512);
    t6521 = (t6519 + t6520);
    t6522 = sqrt(t6521);
    t6523 = (t6522 + 0.0010000000474974513_f32);
    t6524 = (t6515 / t6523);
    t6525 = (t6516 / t6523);
    t6526 = (t6512 / t6523);
    t6527 = (t6525 * t6503);
    t6528 = (t6524 * t6504);
    t6529 = (t6524 * t6505);
    t6530 = (t6525 * t6505);
    t6531 = (t6527 - t6528);
    t6532 = (t6526 * t6504);
    t6533 = (t6526 * t6503);
    t6534 = (t6532 - t6530);
    t6535 = (t6529 - t6533);
    t6536 = (t6503 * 5.0_f32);
    t6538 = (t6505 * 5.0_f32);
    t6539 = (t6524 * 0.5_f32);
    t6541 = (t6526 * 0.5_f32);
    t6542 = (t6539 + origin[0]);
    t6544 = (t6541 + origin[2]);
    t6545 = (t6536 + t6542);
    t6547 = (t6538 + t6544);
    t6548 = (t6503 * 5.0_f32);
    t6550 = (t6505 * 5.0_f32);
    t6551 = (t6524 * 0.5_f32);
    t6553 = (t6526 * 0.5_f32);
    t6554 = (origin[0] - t6551);
    t6556 = (origin[2] - t6553);
    t6557 = (t6548 + t6554);
    t6559 = (t6550 + t6556);
    t6560 = (t6503 * 2.0_f32);
    t6562 = (t6505 * 2.0_f32);
    t6563 = (t6524 * 2.0_f32);
    t6565 = (t6526 * 2.0_f32);
    t6566 = (t6563 + origin[0]);
    t6568 = (t6565 + origin[2]);
    t6569 = (t6560 + t6566);
    t6571 = (t6562 + t6568);
    t6572 = (t6503 * 2.0_f32);
    t6574 = (t6505 * 2.0_f32);
    t6575 = (t6524 * 2.0_f32);
    t6577 = (t6526 * 2.0_f32);
    t6578 = (origin[0] - t6575);
    t6580 = (origin[2] - t6577);
    t6581 = (t6572 + t6578);
    t6583 = (t6574 + t6580);
    t6584 = (t6503 * 5.0_f32);
    t6586 = (t6505 * 5.0_f32);
    t6587 = (t6524 * 2.0_f32);
    t6589 = (t6526 * 2.0_f32);
    t6590 = (t6587 + origin[0]);
    t6592 = (t6589 + origin[2]);
    t6593 = (t6590 - t6584);
    t6595 = (t6592 - t6586);
    t6596 = (t6503 * 5.0_f32);
    t6598 = (t6505 * 5.0_f32);
    t6599 = (t6524 * 2.0_f32);
    t6601 = (t6526 * 2.0_f32);
    t6602 = (origin[0] - t6599);
    t6604 = (origin[2] - t6601);
    t6605 = (t6602 - t6596);
    t6607 = (t6604 - t6598);
    t6608 = terrain.height(t6545, t6547);
    t6609 = (t6545 - 0.0_f32);
    t6610 = (t6608 - 0.0_f32);
    t6611 = (t6547 - 0.0_f32);
    t6612 = (t6610 * 0.0_f32);
    t6613 = (t6609 * 0.0_f32);
    t6614 = (t6612 + t6613);
    t6615 = (t6611 * 0.0_f32);
    t6616 = (t6614 + t6615);
    t6617 = !(t6616 > 9.999999747378752e-05_f32);
    if t6617 {
    } else {
    }
    t6642 = terrain.height(t6557, t6559);
    t6643 = (t6557 - 0.0_f32);
    t6644 = (t6642 - 0.0_f32);
    t6645 = (t6559 - 0.0_f32);
    t6646 = (t6644 * 0.0_f32);
    t6647 = (t6643 * 0.0_f32);
    t6648 = (t6646 + t6647);
    t6649 = (t6645 * 0.0_f32);
    t6650 = (t6648 + t6649);
    t6651 = !(t6650 > 9.999999747378752e-05_f32);
    if t6651 {
    } else {
    }
    t6676 = terrain.height(t6569, t6571);
    t6677 = (t6569 - 0.0_f32);
    t6678 = (t6676 - 0.0_f32);
    t6679 = (t6571 - 0.0_f32);
    t6680 = (t6678 * 0.0_f32);
    t6681 = (t6677 * 0.0_f32);
    t6682 = (t6680 + t6681);
    t6683 = (t6679 * 0.0_f32);
    t6684 = (t6682 + t6683);
    t6685 = !(t6684 > 9.999999747378752e-05_f32);
    if t6685 {
    } else {
    }
    t6710 = terrain.height(t6581, t6583);
    t6711 = (t6581 - 0.0_f32);
    t6712 = (t6710 - 0.0_f32);
    t6713 = (t6583 - 0.0_f32);
    t6714 = (t6712 * 0.0_f32);
    t6715 = (t6711 * 0.0_f32);
    t6716 = (t6714 + t6715);
    t6717 = (t6713 * 0.0_f32);
    t6718 = (t6716 + t6717);
    t6719 = !(t6718 > 9.999999747378752e-05_f32);
    if t6719 {
    } else {
    }
    t6744 = terrain.height(t6593, t6595);
    t6745 = (t6593 - 0.0_f32);
    t6746 = (t6744 - 0.0_f32);
    t6747 = (t6595 - 0.0_f32);
    t6748 = (t6746 * 0.0_f32);
    t6749 = (t6745 * 0.0_f32);
    t6750 = (t6748 + t6749);
    t6751 = (t6747 * 0.0_f32);
    t6752 = (t6750 + t6751);
    t6753 = !(t6752 > 9.999999747378752e-05_f32);
    if t6753 {
    } else {
    }
    t6778 = terrain.height(t6605, t6607);
    t6779 = (t6605 - 0.0_f32);
    t6780 = (t6778 - 0.0_f32);
    t6781 = (t6607 - 0.0_f32);
    t6782 = (t6780 * 0.0_f32);
    t6783 = (t6779 * 0.0_f32);
    t6784 = (t6782 + t6783);
    t6785 = (t6781 * 0.0_f32);
    t6786 = (t6784 + t6785);
    t6787 = !(t6786 > 9.999999747378752e-05_f32);
    if t6787 {
    } else {
    }
    t6812 = (t6524 * 0.5_f32);
    t6813 = (t6525 * 0.5_f32);
    t6814 = (t6526 * 0.5_f32);
    t6815 = (t6503 * 5.0_f32);
    t6816 = (t6504 * 5.0_f32);
    t6817 = (t6505 * 5.0_f32);
    t6818 = (t6815 + origin[0]);
    t6819 = (t6816 + t6507);
    t6820 = (t6817 + origin[2]);
    t6821 = (t6812 + t6818);
    t6822 = (t6813 + t6819);
    t6823 = (t6814 + t6820);
    t6824 = (t6534 + t6821);
    t6825 = (t6535 + t6822);
    t6826 = (t6531 + t6823);
    t6827 = (t6824 - 0.0_f32);
    t6828 = (t6825 - 0.0_f32);
    t6829 = (t6826 - 0.0_f32);
    t6830 = (t6524 * 0.5_f32);
    t6831 = (t6525 * 0.5_f32);
    t6832 = (t6526 * 0.5_f32);
    t6833 = (t6503 * 5.0_f32);
    t6834 = (t6504 * 5.0_f32);
    t6835 = (t6505 * 5.0_f32);
    t6836 = (t6833 + origin[0]);
    t6837 = (t6834 + t6507);
    t6838 = (t6835 + origin[2]);
    t6839 = (t6836 - t6830);
    t6840 = (t6837 - t6831);
    t6841 = (t6838 - t6832);
    t6842 = (t6534 + t6839);
    t6843 = (t6535 + t6840);
    t6844 = (t6531 + t6841);
    t6845 = (t6842 - 0.0_f32);
    t6846 = (t6843 - 0.0_f32);
    t6847 = (t6844 - 0.0_f32);
    t6848 = (t6524 * 2.0_f32);
    t6849 = (t6525 * 2.0_f32);
    t6850 = (t6526 * 2.0_f32);
    t6851 = (t6503 * 2.0_f32);
    t6852 = (t6504 * 2.0_f32);
    t6853 = (t6505 * 2.0_f32);
    t6854 = (t6851 + origin[0]);
    t6855 = (t6852 + t6507);
    t6856 = (t6853 + origin[2]);
    t6857 = (t6848 + t6854);
    t6858 = (t6849 + t6855);
    t6859 = (t6850 + t6856);
    t6860 = (t6534 + t6857);
    t6861 = (t6535 + t6858);
    t6862 = (t6531 + t6859);
    t6863 = (t6860 - 0.0_f32);
    t6864 = (t6861 - 0.0_f32);
    t6865 = (t6862 - 0.0_f32);
    t6866 = (t6524 * 2.0_f32);
    t6867 = (t6525 * 2.0_f32);
    t6868 = (t6526 * 2.0_f32);
    t6869 = (t6503 * 2.0_f32);
    t6870 = (t6504 * 2.0_f32);
    t6871 = (t6505 * 2.0_f32);
    t6872 = (t6869 + origin[0]);
    t6873 = (t6870 + t6507);
    t6874 = (t6871 + origin[2]);
    t6875 = (t6872 - t6866);
    t6876 = (t6873 - t6867);
    t6877 = (t6874 - t6868);
    t6878 = (t6534 + t6875);
    t6879 = (t6535 + t6876);
    t6880 = (t6531 + t6877);
    t6881 = (t6878 - 0.0_f32);
    t6882 = (t6879 - 0.0_f32);
    t6883 = (t6880 - 0.0_f32);
    t6884 = (t6524 * 2.0_f32);
    t6885 = (t6525 * 2.0_f32);
    t6886 = (t6526 * 2.0_f32);
    t6887 = (t6503 * 5.0_f32);
    t6888 = (t6504 * 5.0_f32);
    t6889 = (t6505 * 5.0_f32);
    t6890 = (origin[0] - t6887);
    t6891 = (t6507 - t6888);
    t6892 = (origin[2] - t6889);
    t6893 = (t6884 + t6890);
    t6894 = (t6885 + t6891);
    t6895 = (t6886 + t6892);
    t6896 = (t6534 + t6893);
    t6897 = (t6535 + t6894);
    t6898 = (t6531 + t6895);
    t6899 = (t6896 - 0.0_f32);
    t6900 = (t6897 - 0.0_f32);
    t6901 = (t6898 - 0.0_f32);
    t6902 = (t6524 * 2.0_f32);
    t6903 = (t6525 * 2.0_f32);
    t6904 = (t6526 * 2.0_f32);
    t6905 = (t6503 * 5.0_f32);
    t6906 = (t6504 * 5.0_f32);
    t6907 = (t6505 * 5.0_f32);
    t6908 = (origin[0] - t6905);
    t6909 = (t6507 - t6906);
    t6910 = (origin[2] - t6907);
    t6911 = (t6908 - t6902);
    t6912 = (t6909 - t6903);
    t6913 = (t6910 - t6904);
    t6914 = (t6534 + t6911);
    t6915 = (t6535 + t6912);
    t6916 = (t6531 + t6913);
    t6917 = (t6914 - 0.0_f32);
    t6918 = (t6915 - 0.0_f32);
    t6919 = (t6916 - 0.0_f32);
    t6920 = (t6524 * 1.0_f32);
    t6921 = (t6525 * 1.0_f32);
    t6922 = (t6526 * 1.0_f32);
    t6923 = (t6503 * 2.0_f32);
    t6924 = (t6504 * 2.0_f32);
    t6925 = (t6505 * 2.0_f32);
    t6926 = (t6923 + origin[0]);
    t6927 = (t6924 + t6507);
    t6928 = (t6925 + origin[2]);
    t6929 = (t6920 + t6926);
    t6930 = (t6921 + t6927);
    t6931 = (t6922 + t6928);
    t6932 = (t6929 - t6534);
    t6933 = (t6930 - t6535);
    t6934 = (t6931 - t6531);
    t6935 = (t6932 - 0.0_f32);
    t6936 = (t6933 - 0.0_f32);
    t6937 = (t6934 - 0.0_f32);
    t6938 = (t6524 * 1.0_f32);
    t6939 = (t6525 * 1.0_f32);
    t6940 = (t6526 * 1.0_f32);
    t6941 = (t6503 * 2.0_f32);
    t6942 = (t6504 * 2.0_f32);
    t6943 = (t6505 * 2.0_f32);
    t6944 = (t6941 + origin[0]);
    t6945 = (t6942 + t6507);
    t6946 = (t6943 + origin[2]);
    t6947 = (t6944 - t6938);
    t6948 = (t6945 - t6939);
    t6949 = (t6946 - t6940);
    t6950 = (t6947 - t6534);
    t6951 = (t6948 - t6535);
    t6952 = (t6949 - t6531);
    t6953 = (t6950 - 0.0_f32);
    t6954 = (t6951 - 0.0_f32);
    t6955 = (t6952 - 0.0_f32);
    t6956 = (t6524 * 1.0_f32);
    t6957 = (t6525 * 1.0_f32);
    t6958 = (t6526 * 1.0_f32);
    t6959 = (t6503 * 5.0_f32);
    t6960 = (t6504 * 5.0_f32);
    t6961 = (t6505 * 5.0_f32);
    t6962 = (origin[0] - t6959);
    t6963 = (t6507 - t6960);
    t6964 = (origin[2] - t6961);
    t6965 = (t6956 + t6962);
    t6966 = (t6957 + t6963);
    t6967 = (t6958 + t6964);
    t6968 = (t6965 - t6534);
    t6969 = (t6966 - t6535);
    t6970 = (t6967 - t6531);
    t6971 = (t6968 - 0.0_f32);
    t6972 = (t6969 - 0.0_f32);
    t6973 = (t6970 - 0.0_f32);
    t6974 = (t6524 * 1.0_f32);
    t6975 = (t6525 * 1.0_f32);
    t6976 = (t6526 * 1.0_f32);
    t6977 = (t6503 * 5.0_f32);
    t6978 = (t6504 * 5.0_f32);
    t6979 = (t6505 * 5.0_f32);
    t6980 = (origin[0] - t6977);
    t6981 = (t6507 - t6978);
    t6982 = (origin[2] - t6979);
    t6983 = (t6980 - t6974);
    t6984 = (t6981 - t6975);
    t6985 = (t6982 - t6976);
    t6986 = (t6983 - t6534);
    t6987 = (t6984 - t6535);
    t6988 = (t6985 - t6531);
    t6989 = (t6986 - 0.0_f32);
    t6990 = (t6987 - 0.0_f32);
    t6991 = (t6988 - 0.0_f32);
    t6992 = (t6827 * 0.0_f32);
    t6993 = (t6828 * 0.0_f32);
    t6994 = (t6992 + t6993);
    t6995 = (t6829 * 0.0_f32);
    t6996 = (t6994 + t6995);
    t6997 = !(t6996 > 9.999999747378752e-05_f32);
    if t6997 {
    } else {
    }
    t7018 = (t6846 * 0.0_f32);
    t7019 = (t6845 * 0.0_f32);
    t7020 = (t7018 + t7019);
    t7021 = (t6847 * 0.0_f32);
    t7022 = (t7020 + t7021);
    t7023 = !(t7022 > 9.999999747378752e-05_f32);
    if t7023 {
    } else {
    }
    t7044 = (t6864 * 0.0_f32);
    t7045 = (t6863 * 0.0_f32);
    t7046 = (t7044 + t7045);
    t7047 = (t6865 * 0.0_f32);
    t7048 = (t7046 + t7047);
    t7049 = !(t7048 > 9.999999747378752e-05_f32);
    if t7049 {
    } else {
    }
    t7070 = (t6882 * 0.0_f32);
    t7071 = (t6881 * 0.0_f32);
    t7072 = (t7070 + t7071);
    t7073 = (t6883 * 0.0_f32);
    t7074 = (t7072 + t7073);
    t7075 = !(t7074 > 9.999999747378752e-05_f32);
    if t7075 {
    } else {
    }
    t7096 = (t6900 * 0.0_f32);
    t7097 = (t6899 * 0.0_f32);
    t7098 = (t7097 + t7096);
    t7099 = (t6901 * 0.0_f32);
    t7100 = (t7098 + t7099);
    t7101 = !(t7100 > 9.999999747378752e-05_f32);
    if t7101 {
    } else {
    }
    t7123 = (t6918 * 0.0_f32);
    t7124 = (t6917 * 0.0_f32);
    t7125 = (t7123 + t7124);
    t7126 = (t6919 * 0.0_f32);
    t7127 = (t7125 + t7126);
    t7128 = !(t7127 > 9.999999747378752e-05_f32);
    if t7128 {
    } else {
    }
    t7149 = (t6936 * 0.0_f32);
    t7150 = (t6935 * 0.0_f32);
    t7151 = (t7149 + t7150);
    t7152 = (t6937 * 0.0_f32);
    t7153 = (t7151 + t7152);
    t7154 = !(t7153 > 9.999999747378752e-05_f32);
    if t7154 {
    } else {
    }
    t7175 = (t6954 * 0.0_f32);
    t7176 = (t6953 * 0.0_f32);
    t7177 = (t7175 + t7176);
    t7178 = (t6955 * 0.0_f32);
    t7179 = (t7177 + t7178);
    t7180 = !(t7179 > 9.999999747378752e-05_f32);
    if t7180 {
    } else {
    }
    t7201 = (t6972 * 0.0_f32);
    t7202 = (t6971 * 0.0_f32);
    t7203 = (t7201 + t7202);
    t7204 = (t6973 * 0.0_f32);
    t7205 = (t7203 + t7204);
    t7206 = !(t7205 > 9.999999747378752e-05_f32);
    if t7206 {
    } else {
    }
    t7227 = (t6990 * 0.0_f32);
    t7228 = (t6989 * 0.0_f32);
    t7229 = (t7227 + t7228);
    t7230 = (t6991 * 0.0_f32);
    t7231 = (t7229 + t7230);
    t7232 = !(t7231 > 9.999999747378752e-05_f32);
    if t7232 {
    } else {
    }
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 176,
        points: vec![
            [t6863, t6864, t6865],
            [t6827, t6828, t6829],
            [t6845, t6846, t6847],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 176,
        points: vec![
            [t6863, t6864, t6865],
            [t6845, t6846, t6847],
            [t6881, t6882, t6883],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 176,
        points: vec![
            [t6863, t6864, t6865],
            [t6881, t6882, t6883],
            [t6899, t6900, t6901],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 176,
        points: vec![
            [t6899, t6900, t6901],
            [t6881, t6882, t6883],
            [t6917, t6918, t6919],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 176,
        points: vec![
            [t6827, t6828, t6829],
            [t6935, t6936, t6937],
            [t6845, t6846, t6847],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 176,
        points: vec![
            [t6935, t6936, t6937],
            [t6953, t6954, t6955],
            [t6845, t6846, t6847],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 176,
        points: vec![
            [t6827, t6828, t6829],
            [t6863, t6864, t6865],
            [t6935, t6936, t6937],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 176,
        points: vec![
            [t6881, t6882, t6883],
            [t6845, t6846, t6847],
            [t6953, t6954, t6955],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 176,
        points: vec![
            [t6863, t6864, t6865],
            [t6899, t6900, t6901],
            [t6935, t6936, t6937],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 176,
        points: vec![
            [t6917, t6918, t6919],
            [t6881, t6882, t6883],
            [t6953, t6954, t6955],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 176,
        points: vec![
            [t6935, t6936, t6937],
            [t6899, t6900, t6901],
            [t6971, t6972, t6973],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 176,
        points: vec![
            [t6917, t6918, t6919],
            [t6953, t6954, t6955],
            [t6989, t6990, t6991],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 176,
        points: vec![
            [t6917, t6918, t6919],
            [t6989, t6990, t6991],
            [t6899, t6900, t6901],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 176,
        points: vec![
            [t6899, t6900, t6901],
            [t6989, t6990, t6991],
            [t6971, t6972, t6973],
        ],
    });
    t7255 = (t6503 * 3.0_f32);
    t7256 = (t6504 * 3.0_f32);
    t7257 = (t6505 * 3.0_f32);
    t7258 = (t6534 * 0.30000001192092896_f32);
    t7259 = (t6535 * 0.30000001192092896_f32);
    t7260 = (t6531 * 0.30000001192092896_f32);
    t7261 = (t6524 * 1.5_f32);
    t7262 = (t6525 * 1.5_f32);
    t7263 = (t6526 * 1.5_f32);
    t7264 = (t6503 * 0.800000011920929_f32);
    t7265 = (t6504 * 0.800000011920929_f32);
    t7266 = (t6505 * 0.800000011920929_f32);
    t7267 = (t6534 * 1.2999999523162842_f32);
    t7268 = (t6535 * 1.2999999523162842_f32);
    t7269 = (t6531 * 1.2999999523162842_f32);
    t7270 = (t7267 + origin[0]);
    t7271 = (t7268 + t6507);
    t7272 = (t7269 + origin[2]);
    t7273 = (t7270 - t7264);
    t7274 = (t7271 - t7265);
    t7275 = (t7272 - t7266);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 176,
        points: vec![
            [t7273, t7274, t7275],
            [t7261, t7262, t7263],
            [t7258, t7259, t7260],
            [t7255, t7256, t7257],
        ],
    });
    t7276 = (t6503 * 2.5_f32);
    t7277 = (t6504 * 2.5_f32);
    t7278 = (t6505 * 2.5_f32);
    t7279 = (t6534 * 0.30000001192092896_f32);
    t7280 = (t6535 * 0.30000001192092896_f32);
    t7281 = (t6531 * 0.30000001192092896_f32);
    t7282 = (t6524 * 1.5_f32);
    t7283 = (t6525 * 1.5_f32);
    t7284 = (t6526 * 1.5_f32);
    t7285 = (t6503 * 1.2999999523162842_f32);
    t7286 = (t6504 * 1.2999999523162842_f32);
    t7287 = (t6505 * 1.2999999523162842_f32);
    t7288 = (t6534 * 1.899999976158142_f32);
    t7289 = (t6535 * 1.899999976158142_f32);
    t7290 = (t6531 * 1.899999976158142_f32);
    t7291 = (t7288 + origin[0]);
    t7292 = (t7289 + t6507);
    t7293 = (t7290 + origin[2]);
    t7294 = (t7291 - t7285);
    t7295 = (t7292 - t7286);
    t7296 = (t7293 - t7287);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 184,
        points: vec![
            [t7294, t7295, t7296],
            [t7282, t7283, t7284],
            [t7279, t7280, t7281],
            [t7276, t7277, t7278],
        ],
    });
    t7297 = (t6503 * 2.5_f32);
    t7298 = (t6504 * 2.5_f32);
    t7299 = (t6505 * 2.5_f32);
    t7300 = (t6503 * 0.5_f32);
    t7301 = (t6504 * 0.5_f32);
    t7302 = (t6505 * 0.5_f32);
    t7303 = (t6534 * 0.30000001192092896_f32);
    t7304 = (t6535 * 0.30000001192092896_f32);
    t7305 = (t6531 * 0.30000001192092896_f32);
    t7306 = (t7303 - t7300);
    t7307 = (t7304 - t7301);
    t7308 = (t7305 - t7302);
    t7309 = (t6524 * 1.5_f32);
    t7310 = (t6525 * 1.5_f32);
    t7311 = (t6526 * 1.5_f32);
    t7312 = (t6503 * 0.800000011920929_f32);
    t7313 = (t6504 * 0.800000011920929_f32);
    t7314 = (t6505 * 0.800000011920929_f32);
    t7315 = (t6534 * 1.899999976158142_f32);
    t7316 = (t6535 * 1.899999976158142_f32);
    t7317 = (t6531 * 1.899999976158142_f32);
    t7318 = (t7315 + origin[0]);
    t7319 = (t7316 + t6507);
    t7320 = (t7317 + origin[2]);
    t7321 = (t7318 - t7312);
    t7322 = (t7319 - t7313);
    t7323 = (t7320 - t7314);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 184,
        points: vec![
            [t7321, t7322, t7323],
            [t7309, t7310, t7311],
            [t7306, t7307, t7308],
            [t7297, t7298, t7299],
        ],
    });
    t7324 = (t6503 * 2.5_f32);
    t7325 = (t6504 * 2.5_f32);
    t7326 = (t6505 * 2.5_f32);
    t7327 = (t6534 * 0.10000000149011612_f32);
    t7328 = (t6535 * 0.10000000149011612_f32);
    t7329 = (t6531 * 0.10000000149011612_f32);
    t7330 = (t6524 * 1.5_f32);
    t7331 = (t6525 * 1.5_f32);
    t7332 = (t6526 * 1.5_f32);
    t7333 = (t6503 * 1.2999999523162842_f32);
    t7334 = (t6504 * 1.2999999523162842_f32);
    t7335 = (t6505 * 1.2999999523162842_f32);
    t7336 = (t6534 * 2.299999952316284_f32);
    t7337 = (t6535 * 2.299999952316284_f32);
    t7338 = (t6531 * 2.299999952316284_f32);
    t7339 = (t7336 + origin[0]);
    t7340 = (t7337 + t6507);
    t7341 = (t7338 + origin[2]);
    t7342 = (t7339 - t7333);
    t7343 = (t7340 - t7334);
    t7344 = (t7341 - t7335);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 176,
        points: vec![
            [t7342, t7343, t7344],
            [t7330, t7331, t7332],
            [t7327, t7328, t7329],
            [t7324, t7325, t7326],
        ],
    });
    t7345 = (t6534 * 2.4000000953674316_f32);
    t7346 = (t6535 * 2.4000000953674316_f32);
    t7347 = (t6531 * 2.4000000953674316_f32);
    t7348 = (t6524 * 1.2000000476837158_f32);
    t7349 = (t6525 * 1.2000000476837158_f32);
    t7350 = (t6526 * 1.2000000476837158_f32);
    t7351 = (t6503 * 0.5_f32);
    t7352 = (t6504 * 0.5_f32);
    t7353 = (t6505 * 0.5_f32);
    t7354 = (t7351 + origin[0]);
    t7355 = (t7352 + t6507);
    t7356 = (t7353 + origin[2]);
    t7357 = (t7348 + t7354);
    t7358 = (t7349 + t7355);
    t7359 = (t7350 + t7356);
    t7360 = (t7345 + t7357);
    t7361 = (t7346 + t7358);
    t7362 = (t7347 + t7359);
    t7363 = (t7360 - 0.0_f32);
    t7364 = (t7361 - 0.0_f32);
    t7365 = (t7362 - 0.0_f32);
    t7366 = (t6534 * 2.4000000953674316_f32);
    t7367 = (t6535 * 2.4000000953674316_f32);
    t7368 = (t6531 * 2.4000000953674316_f32);
    t7369 = (t6524 * 1.2000000476837158_f32);
    t7370 = (t6525 * 1.2000000476837158_f32);
    t7371 = (t6526 * 1.2000000476837158_f32);
    t7372 = (t6503 * 0.5_f32);
    t7373 = (t6504 * 0.5_f32);
    t7374 = (t6505 * 0.5_f32);
    t7375 = (t7372 + origin[0]);
    t7376 = (t7373 + t6507);
    t7377 = (t7374 + origin[2]);
    t7378 = (t7375 - t7369);
    t7379 = (t7376 - t7370);
    t7380 = (t7377 - t7371);
    t7381 = (t7366 + t7378);
    t7382 = (t7367 + t7379);
    t7383 = (t7368 + t7380);
    t7384 = (t7381 - 0.0_f32);
    t7385 = (t7382 - 0.0_f32);
    t7386 = (t7383 - 0.0_f32);
    t7387 = (t6534 * 2.4000000953674316_f32);
    t7388 = (t6535 * 2.4000000953674316_f32);
    t7389 = (t6531 * 2.4000000953674316_f32);
    t7390 = (t6524 * 1.2000000476837158_f32);
    t7391 = (t6525 * 1.2000000476837158_f32);
    t7392 = (t6526 * 1.2000000476837158_f32);
    t7393 = (t6503 * 3.5_f32);
    t7394 = (t6504 * 3.5_f32);
    t7395 = (t6505 * 3.5_f32);
    t7396 = (origin[0] - t7393);
    t7397 = (t6507 - t7394);
    t7398 = (origin[2] - t7395);
    t7399 = (t7390 + t7396);
    t7400 = (t7391 + t7397);
    t7401 = (t7392 + t7398);
    t7402 = (t7387 + t7399);
    t7403 = (t7388 + t7400);
    t7404 = (t7389 + t7401);
    t7405 = (t7402 - 0.0_f32);
    t7406 = (t7403 - 0.0_f32);
    t7407 = (t7404 - 0.0_f32);
    t7408 = (t6534 * 2.4000000953674316_f32);
    t7409 = (t6535 * 2.4000000953674316_f32);
    t7410 = (t6531 * 2.4000000953674316_f32);
    t7411 = (t6524 * 1.2000000476837158_f32);
    t7412 = (t6525 * 1.2000000476837158_f32);
    t7413 = (t6526 * 1.2000000476837158_f32);
    t7414 = (t6503 * 3.5_f32);
    t7415 = (t6504 * 3.5_f32);
    t7416 = (t6505 * 3.5_f32);
    t7417 = (origin[0] - t7414);
    t7418 = (t6507 - t7415);
    t7419 = (origin[2] - t7416);
    t7420 = (t7417 - t7411);
    t7421 = (t7418 - t7412);
    t7422 = (t7419 - t7413);
    t7423 = (t7408 + t7420);
    t7424 = (t7409 + t7421);
    t7425 = (t7410 + t7422);
    t7426 = (t7423 - 0.0_f32);
    t7427 = (t7424 - 0.0_f32);
    t7428 = (t7425 - 0.0_f32);
    t7429 = (t6534 * 3.0_f32);
    t7430 = (t6535 * 3.0_f32);
    t7431 = (t6531 * 3.0_f32);
    t7432 = (t6524 * 1.0_f32);
    t7433 = (t6525 * 1.0_f32);
    t7434 = (t6526 * 1.0_f32);
    t7435 = (t6503 * 0.5_f32);
    t7436 = (t6504 * 0.5_f32);
    t7437 = (t6505 * 0.5_f32);
    t7438 = (origin[0] - t7435);
    t7439 = (t6507 - t7436);
    t7440 = (origin[2] - t7437);
    t7441 = (t7432 + t7438);
    t7442 = (t7433 + t7439);
    t7443 = (t7434 + t7440);
    t7444 = (t7429 + t7441);
    t7445 = (t7430 + t7442);
    t7446 = (t7431 + t7443);
    t7447 = (t7444 - 0.0_f32);
    t7448 = (t7445 - 0.0_f32);
    t7449 = (t7446 - 0.0_f32);
    t7450 = (t6534 * 3.0_f32);
    t7451 = (t6535 * 3.0_f32);
    t7452 = (t6531 * 3.0_f32);
    t7453 = (t6524 * 1.0_f32);
    t7454 = (t6525 * 1.0_f32);
    t7455 = (t6526 * 1.0_f32);
    t7456 = (t6503 * 0.5_f32);
    t7457 = (t6504 * 0.5_f32);
    t7458 = (t6505 * 0.5_f32);
    t7459 = (origin[0] - t7456);
    t7460 = (t6507 - t7457);
    t7461 = (origin[2] - t7458);
    t7462 = (t7459 - t7453);
    t7463 = (t7460 - t7454);
    t7464 = (t7461 - t7455);
    t7465 = (t7450 + t7462);
    t7466 = (t7451 + t7463);
    t7467 = (t7452 + t7464);
    t7468 = (t7465 - 0.0_f32);
    t7469 = (t7466 - 0.0_f32);
    t7470 = (t7467 - 0.0_f32);
    t7471 = (t6534 * 3.0_f32);
    t7472 = (t6535 * 3.0_f32);
    t7473 = (t6531 * 3.0_f32);
    t7474 = (t6524 * 1.0_f32);
    t7475 = (t6525 * 1.0_f32);
    t7476 = (t6526 * 1.0_f32);
    t7477 = (t6503 * 1.5_f32);
    t7478 = (t6504 * 1.5_f32);
    t7479 = (t6505 * 1.5_f32);
    t7480 = (origin[0] - t7477);
    t7481 = (t6507 - t7478);
    t7482 = (origin[2] - t7479);
    t7483 = (t7474 + t7480);
    t7484 = (t7475 + t7481);
    t7485 = (t7476 + t7482);
    t7486 = (t7471 + t7483);
    t7487 = (t7472 + t7484);
    t7488 = (t7473 + t7485);
    t7489 = (t7486 - 0.0_f32);
    t7490 = (t7487 - 0.0_f32);
    t7491 = (t7488 - 0.0_f32);
    t7492 = (t6534 * 3.0_f32);
    t7493 = (t6535 * 3.0_f32);
    t7494 = (t6531 * 3.0_f32);
    t7495 = (t6524 * 1.0_f32);
    t7496 = (t6525 * 1.0_f32);
    t7497 = (t6526 * 1.0_f32);
    t7498 = (t6503 * 1.5_f32);
    t7499 = (t6504 * 1.5_f32);
    t7500 = (t6505 * 1.5_f32);
    t7501 = (origin[0] - t7498);
    t7502 = (t6507 - t7499);
    t7503 = (origin[2] - t7500);
    t7504 = (t7501 - t7495);
    t7505 = (t7502 - t7496);
    t7506 = (t7503 - t7497);
    t7507 = (t7492 + t7504);
    t7508 = (t7493 + t7505);
    t7509 = (t7494 + t7506);
    t7510 = (t7507 - 0.0_f32);
    t7511 = (t7508 - 0.0_f32);
    t7512 = (t7509 - 0.0_f32);
    t7513 = (t7363 * 0.0_f32);
    t7514 = (t7364 * 0.0_f32);
    t7515 = (t7513 + t7514);
    t7516 = (t7365 * 0.0_f32);
    t7517 = (t7515 + t7516);
    t7518 = !(t7517 > 9.999999747378752e-05_f32);
    if t7518 {
    } else {
    }
    t7539 = (t7385 * 0.0_f32);
    t7540 = (t7384 * 0.0_f32);
    t7541 = (t7539 + t7540);
    t7542 = (t7386 * 0.0_f32);
    t7543 = (t7541 + t7542);
    t7544 = !(t7543 > 9.999999747378752e-05_f32);
    if t7544 {
    } else {
    }
    t7565 = (t7406 * 0.0_f32);
    t7566 = (t7405 * 0.0_f32);
    t7567 = (t7565 + t7566);
    t7568 = (t7407 * 0.0_f32);
    t7569 = (t7567 + t7568);
    t7570 = !(t7569 > 9.999999747378752e-05_f32);
    if t7570 {
    } else {
    }
    t7591 = (t7427 * 0.0_f32);
    t7592 = (t7426 * 0.0_f32);
    t7593 = (t7591 + t7592);
    t7594 = (t7428 * 0.0_f32);
    t7595 = (t7593 + t7594);
    t7596 = !(t7595 > 9.999999747378752e-05_f32);
    if t7596 {
    } else {
    }
    t7617 = (t7448 * 0.0_f32);
    t7618 = (t7447 * 0.0_f32);
    t7619 = (t7618 + t7617);
    t7620 = (t7449 * 0.0_f32);
    t7621 = (t7619 + t7620);
    t7622 = !(t7621 > 9.999999747378752e-05_f32);
    if t7622 {
    } else {
    }
    t7644 = (t7469 * 0.0_f32);
    t7645 = (t7468 * 0.0_f32);
    t7646 = (t7644 + t7645);
    t7647 = (t7470 * 0.0_f32);
    t7648 = (t7646 + t7647);
    t7649 = !(t7648 > 9.999999747378752e-05_f32);
    if t7649 {
    } else {
    }
    t7670 = (t7490 * 0.0_f32);
    t7671 = (t7489 * 0.0_f32);
    t7672 = (t7670 + t7671);
    t7673 = (t7491 * 0.0_f32);
    t7674 = (t7672 + t7673);
    t7675 = !(t7674 > 9.999999747378752e-05_f32);
    if t7675 {
    } else {
    }
    t7696 = (t7511 * 0.0_f32);
    t7697 = (t7510 * 0.0_f32);
    t7698 = (t7696 + t7697);
    t7699 = (t7512 * 0.0_f32);
    t7700 = (t7698 + t7699);
    t7701 = !(t7700 > 9.999999747378752e-05_f32);
    if t7701 {
    } else {
    }
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 184,
        points: vec![
            [t7363, t7364, t7365],
            [t7384, t7385, t7386],
            [t7447, t7448, t7449],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 184,
        points: vec![
            [t7447, t7448, t7449],
            [t7384, t7385, t7386],
            [t7468, t7469, t7470],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 184,
        points: vec![
            [t7405, t7406, t7407],
            [t7363, t7364, t7365],
            [t7447, t7448, t7449],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 184,
        points: vec![
            [t7405, t7406, t7407],
            [t7447, t7448, t7449],
            [t7489, t7490, t7491],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 184,
        points: vec![
            [t7384, t7385, t7386],
            [t7426, t7427, t7428],
            [t7468, t7469, t7470],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 184,
        points: vec![
            [t7510, t7511, t7512],
            [t7426, t7427, t7428],
            [t7468, t7469, t7470],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 184,
        points: vec![
            [t7384, t7385, t7386],
            [t7363, t7364, t7365],
            [t7447, t7448, t7449],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 184,
        points: vec![
            [t7384, t7385, t7386],
            [t7447, t7448, t7449],
            [t7468, t7469, t7470],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 184,
        points: vec![
            [t7363, t7364, t7365],
            [t7405, t7406, t7407],
            [t7447, t7448, t7449],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 184,
        points: vec![
            [t7447, t7448, t7449],
            [t7405, t7406, t7407],
            [t7489, t7490, t7491],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 184,
        points: vec![
            [t7426, t7427, t7428],
            [t7384, t7385, t7386],
            [t7468, t7469, t7470],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 184,
        points: vec![
            [t7426, t7427, t7428],
            [t7510, t7511, t7512],
            [t7468, t7469, t7470],
        ],
    });
}

pub fn kind_16(
    kind: u8,
    terrain: &Terrain,
    origin: V3,
    axis: V3,
    water: f32,
    rng: &mut RandomState,
    out: &mut Vec<Primitive>,
) {
    let mut t7724: f32 = 0.0;
    let mut t7725: f32 = 0.0;
    let mut t7726: f32 = 0.0;
    let mut t7727: f32 = 0.0;
    let mut t7728: f32 = 0.0;
    let mut t7729: f32 = 0.0;
    let mut t7730: f32 = 0.0;
    let mut t7731: f32 = 0.0;
    let mut t7732: f32 = 0.0;
    let mut t7733: f32 = 0.0;
    let mut t7734: f32 = 0.0;
    let mut t7735: f32 = 0.0;
    let mut t7736: f32 = 0.0;
    let mut t7737: f32 = 0.0;
    let mut t7738: f32 = 0.0;
    let mut t7739: f32 = 0.0;
    let mut t7740: f32 = 0.0;
    let mut t7741: f32 = 0.0;
    let mut t7742: f32 = 0.0;
    let mut t7743: f32 = 0.0;
    let mut t7744: f32 = 0.0;
    let mut t7745: f32 = 0.0;
    let mut t7746: f32 = 0.0;
    let mut t7747: f32 = 0.0;
    let mut t7748: f32 = 0.0;
    let mut t7749: f32 = 0.0;
    let mut t7750: f32 = 0.0;
    let mut t7751: f32 = 0.0;
    let mut t7752: f32 = 0.0;
    let mut t7753: f32 = 0.0;
    let mut t7754: f32 = 0.0;
    let mut t7755: f32 = 0.0;
    let mut t7756: f32 = 0.0;
    let mut t7757: f32 = 0.0;
    let mut t7758: f32 = 0.0;
    let mut t7759: f32 = 0.0;
    let mut t7760: f32 = 0.0;
    let mut t7761: f32 = 0.0;
    let mut t7762: f32 = 0.0;
    let mut t7763: f32 = 0.0;
    let mut t7764: f32 = 0.0;
    let mut t7765: f32 = 0.0;
    let mut t7766: f32 = 0.0;
    let mut t7767: f32 = 0.0;
    let mut t7768: f32 = 0.0;
    let mut t7769: f32 = 0.0;
    let mut t7770: f32 = 0.0;
    let mut t7771: f32 = 0.0;
    let mut t7772: f32 = 0.0;
    let mut t7773: f32 = 0.0;
    let mut t7774: f32 = 0.0;
    let mut t7775: f32 = 0.0;
    let mut t7776: f32 = 0.0;
    let mut t7777: f32 = 0.0;
    let mut t7778: f32 = 0.0;
    let mut t7779: f32 = 0.0;
    let mut t7780: f32 = 0.0;
    let mut t7781: f32 = 0.0;
    let mut t7782: f32 = 0.0;
    let mut t7783: f32 = 0.0;
    let mut t7784: f32 = 0.0;
    let mut t7785: f32 = 0.0;
    let mut t7786: f32 = 0.0;
    let mut t7787: f32 = 0.0;
    let mut t7788: f32 = 0.0;
    let mut t7789: f32 = 0.0;
    let mut t7790: f32 = 0.0;
    let mut t7791: f32 = 0.0;
    let mut t7792: f32 = 0.0;
    let mut t7793: f32 = 0.0;
    let mut t7794: f32 = 0.0;
    let mut t7795: f32 = 0.0;
    let mut t7796: f32 = 0.0;
    let mut t7797: f32 = 0.0;
    let mut t7798: f32 = 0.0;
    let mut t7799: f32 = 0.0;
    let mut t7800: f32 = 0.0;
    let mut t7801: f32 = 0.0;
    let mut t7802: f32 = 0.0;
    let mut t7803: f32 = 0.0;
    let mut t7804: f32 = 0.0;
    let mut t7805: f32 = 0.0;
    let mut t7806: f32 = 0.0;
    let mut t7807: f32 = 0.0;
    let mut t7808: f32 = 0.0;
    let mut t7809: f32 = 0.0;
    let mut t7810: f32 = 0.0;
    let mut t7811: f32 = 0.0;
    let mut t7812: f32 = 0.0;
    let mut t7813: f32 = 0.0;
    let mut t7814: f32 = 0.0;
    let mut t7815: f32 = 0.0;
    let mut t7816: f32 = 0.0;
    let mut t7817: f32 = 0.0;
    let mut t7818: f32 = 0.0;
    let mut t7819: f32 = 0.0;
    let mut t7820: f32 = 0.0;
    let mut t7821: f32 = 0.0;
    let mut t7822: f32 = 0.0;
    let mut t7823: f32 = 0.0;
    let mut t7824: f32 = 0.0;
    let mut t7825: f32 = 0.0;
    let mut t7826: f32 = 0.0;
    let mut t7827: f32 = 0.0;
    let mut t7828: f32 = 0.0;
    let mut t7829: f32 = 0.0;
    let mut t7830: f32 = 0.0;
    let mut t7831: bool = false;
    let mut t7832: f32 = 0.0;
    let mut t7833: f32 = 0.0;
    let mut t7834: f32 = 0.0;
    let mut t7835: f32 = 0.0;
    let mut t7836: f32 = 0.0;
    let mut t7837: f32 = 0.0;
    let mut t7838: f32 = 0.0;
    let mut t7839: f32 = 0.0;
    let mut t7840: f32 = 0.0;
    let mut t7841: bool = false;
    let mut t7866: f32 = 0.0;
    let mut t7867: bool = false;
    let mut t7868: f32 = 0.0;
    let mut t7869: f32 = 0.0;
    let mut t7870: f32 = 0.0;
    let mut t7871: f32 = 0.0;
    let mut t7872: f32 = 0.0;
    let mut t7873: f32 = 0.0;
    let mut t7874: f32 = 0.0;
    let mut t7875: f32 = 0.0;
    let mut t7876: f32 = 0.0;
    let mut t7877: bool = false;
    let mut t7902: f32 = 0.0;
    let mut t7903: bool = false;
    let mut t7904: f32 = 0.0;
    let mut t7905: f32 = 0.0;
    let mut t7906: f32 = 0.0;
    let mut t7907: f32 = 0.0;
    let mut t7908: f32 = 0.0;
    let mut t7909: f32 = 0.0;
    let mut t7910: f32 = 0.0;
    let mut t7911: f32 = 0.0;
    let mut t7912: f32 = 0.0;
    let mut t7913: bool = false;
    let mut t7938: f32 = 0.0;
    let mut t7939: bool = false;
    let mut t7940: f32 = 0.0;
    let mut t7941: f32 = 0.0;
    let mut t7942: f32 = 0.0;
    let mut t7943: f32 = 0.0;
    let mut t7944: f32 = 0.0;
    let mut t7945: f32 = 0.0;
    let mut t7946: f32 = 0.0;
    let mut t7947: f32 = 0.0;
    let mut t7948: f32 = 0.0;
    let mut t7949: bool = false;
    let mut t7974: f32 = 0.0;
    let mut t7975: bool = false;
    let mut t7976: f32 = 0.0;
    let mut t7977: f32 = 0.0;
    let mut t7978: f32 = 0.0;
    let mut t7979: f32 = 0.0;
    let mut t7980: f32 = 0.0;
    let mut t7981: f32 = 0.0;
    let mut t7982: f32 = 0.0;
    let mut t7983: f32 = 0.0;
    let mut t7984: f32 = 0.0;
    let mut t7985: bool = false;
    let mut t8010: f32 = 0.0;
    let mut t8011: bool = false;
    let mut t8012: f32 = 0.0;
    let mut t8013: f32 = 0.0;
    let mut t8014: f32 = 0.0;
    let mut t8015: f32 = 0.0;
    let mut t8016: f32 = 0.0;
    let mut t8017: f32 = 0.0;
    let mut t8018: f32 = 0.0;
    let mut t8019: f32 = 0.0;
    let mut t8020: f32 = 0.0;
    let mut t8021: bool = false;
    let mut t8046: f32 = 0.0;
    let mut t8047: f32 = 0.0;
    let mut t8048: f32 = 0.0;
    let mut t8049: f32 = 0.0;
    let mut t8050: f32 = 0.0;
    let mut t8051: f32 = 0.0;
    let mut t8052: f32 = 0.0;
    let mut t8053: f32 = 0.0;
    let mut t8054: f32 = 0.0;
    t7724 = (axis[0] * 1.0_f32);
    t7725 = (axis[1] * 0.0_f32);
    t7726 = (0.0_f32 * axis[0]);
    t7727 = (0.0_f32 * axis[1]);
    t7728 = (t7725 - t7724);
    t7729 = (axis[2] * 1.0_f32);
    t7730 = (axis[2] * 0.0_f32);
    t7731 = (t7729 - t7727);
    t7732 = (t7726 - t7730);
    t7733 = (t7731 * t7731);
    t7734 = (t7732 * t7732);
    t7735 = (t7734 + t7733);
    t7736 = (t7728 * t7728);
    t7737 = (t7735 + t7736);
    t7738 = sqrt(t7737);
    t7739 = (t7738 + 0.0010000000474974513_f32);
    t7740 = (t7731 / t7739);
    t7741 = (t7732 / t7739);
    t7742 = (t7728 / t7739);
    t7743 = (t7741 * axis[0]);
    t7744 = (t7740 * axis[1]);
    t7745 = (t7740 * axis[2]);
    t7746 = (t7741 * axis[2]);
    t7747 = (t7743 - t7744);
    t7748 = (t7742 * axis[1]);
    t7749 = (t7742 * axis[0]);
    t7750 = (t7748 - t7746);
    t7751 = (t7745 - t7749);
    t7752 = (axis[0] * 4.0_f32);
    t7753 = (axis[1] * 4.0_f32);
    t7754 = (axis[2] * 4.0_f32);
    t7755 = (t7740 * 1.5_f32);
    t7756 = (t7741 * 1.5_f32);
    t7757 = (t7742 * 1.5_f32);
    t7758 = (t7755 + origin[0]);
    t7759 = (t7756 + water);
    t7760 = (t7757 + origin[2]);
    t7761 = (t7752 + t7758);
    t7762 = (t7753 + t7759);
    t7763 = (t7754 + t7760);
    t7764 = (t7761 - t7750);
    t7765 = (t7762 - t7751);
    t7766 = (t7763 - t7747);
    t7767 = (axis[0] * 4.0_f32);
    t7768 = (axis[1] * 4.0_f32);
    t7769 = (axis[2] * 4.0_f32);
    t7770 = (t7740 * 1.5_f32);
    t7771 = (t7741 * 1.5_f32);
    t7772 = (t7742 * 1.5_f32);
    t7773 = (origin[0] - t7770);
    t7774 = (water - t7771);
    t7775 = (origin[2] - t7772);
    t7776 = (t7767 + t7773);
    t7777 = (t7768 + t7774);
    t7778 = (t7769 + t7775);
    t7779 = (t7776 - t7750);
    t7780 = (t7777 - t7751);
    t7781 = (t7778 - t7747);
    t7782 = (t7740 * 1.5_f32);
    t7783 = (t7741 * 1.5_f32);
    t7784 = (t7742 * 1.5_f32);
    t7785 = (t7782 + origin[0]);
    t7786 = (t7783 + water);
    t7787 = (t7784 + origin[2]);
    t7788 = (t7785 - t7750);
    t7789 = (t7786 - t7751);
    t7790 = (t7787 - t7747);
    t7791 = (t7740 * 1.5_f32);
    t7792 = (t7741 * 1.5_f32);
    t7793 = (t7742 * 1.5_f32);
    t7794 = (origin[0] - t7791);
    t7795 = (water - t7792);
    t7796 = (origin[2] - t7793);
    t7797 = (t7794 - t7750);
    t7798 = (t7795 - t7751);
    t7799 = (t7796 - t7747);
    t7800 = (axis[0] * 4.0_f32);
    t7801 = (axis[1] * 4.0_f32);
    t7802 = (axis[2] * 4.0_f32);
    t7803 = (t7740 * 1.5_f32);
    t7804 = (t7741 * 1.5_f32);
    t7805 = (t7742 * 1.5_f32);
    t7806 = (t7803 + origin[0]);
    t7807 = (t7804 + water);
    t7808 = (t7805 + origin[2]);
    t7809 = (t7806 - t7800);
    t7810 = (t7807 - t7801);
    t7811 = (t7808 - t7802);
    t7812 = (t7809 - t7750);
    t7813 = (t7810 - t7751);
    t7814 = (t7811 - t7747);
    t7815 = (axis[0] * 4.0_f32);
    t7816 = (axis[1] * 4.0_f32);
    t7817 = (axis[2] * 4.0_f32);
    t7818 = (t7740 * 1.5_f32);
    t7819 = (t7741 * 1.5_f32);
    t7820 = (t7742 * 1.5_f32);
    t7821 = (origin[0] - t7818);
    t7822 = (water - t7819);
    t7823 = (origin[2] - t7820);
    t7824 = (t7821 - t7815);
    t7825 = (t7822 - t7816);
    t7826 = (t7823 - t7817);
    t7827 = (t7824 - t7750);
    t7828 = (t7825 - t7751);
    t7829 = (t7826 - t7747);
    t7830 = terrain.height(t7764, t7766);
    t7831 = !(t7765 > t7830);
    if t7831 {
    } else {
    }
    t7832 = if t7831 { t7765 } else { t7830 };
    t7833 = (t7764 - 0.0_f32);
    t7834 = (t7832 - 0.0_f32);
    t7835 = (t7766 - 0.0_f32);
    t7836 = (t7834 * 0.0_f32);
    t7837 = (t7833 * 0.0_f32);
    t7838 = (t7837 + t7836);
    t7839 = (t7835 * 0.0_f32);
    t7840 = (t7838 + t7839);
    t7841 = !(t7840 > 9.999999747378752e-05_f32);
    if t7841 {
    } else {
    }
    t7866 = terrain.height(t7779, t7781);
    t7867 = !(t7780 > t7866);
    if t7867 {
    } else {
    }
    t7868 = if t7867 { t7780 } else { t7866 };
    t7869 = (t7779 - 0.0_f32);
    t7870 = (t7868 - 0.0_f32);
    t7871 = (t7781 - 0.0_f32);
    t7872 = (t7870 * 0.0_f32);
    t7873 = (t7869 * 0.0_f32);
    t7874 = (t7873 + t7872);
    t7875 = (t7871 * 0.0_f32);
    t7876 = (t7874 + t7875);
    t7877 = !(t7876 > 9.999999747378752e-05_f32);
    if t7877 {
    } else {
    }
    t7902 = terrain.height(t7788, t7790);
    t7903 = !(t7789 > t7902);
    if t7903 {
    } else {
    }
    t7904 = if t7903 { t7789 } else { t7902 };
    t7905 = (t7788 - 0.0_f32);
    t7906 = (t7904 - 0.0_f32);
    t7907 = (t7790 - 0.0_f32);
    t7908 = (t7906 * 0.0_f32);
    t7909 = (t7905 * 0.0_f32);
    t7910 = (t7909 + t7908);
    t7911 = (t7907 * 0.0_f32);
    t7912 = (t7910 + t7911);
    t7913 = !(t7912 > 9.999999747378752e-05_f32);
    if t7913 {
    } else {
    }
    t7938 = terrain.height(t7797, t7799);
    t7939 = !(t7798 > t7938);
    if t7939 {
    } else {
    }
    t7940 = if t7939 { t7798 } else { t7938 };
    t7941 = (t7797 - 0.0_f32);
    t7942 = (t7940 - 0.0_f32);
    t7943 = (t7799 - 0.0_f32);
    t7944 = (t7942 * 0.0_f32);
    t7945 = (t7941 * 0.0_f32);
    t7946 = (t7945 + t7944);
    t7947 = (t7943 * 0.0_f32);
    t7948 = (t7946 + t7947);
    t7949 = !(t7948 > 9.999999747378752e-05_f32);
    if t7949 {
    } else {
    }
    t7974 = terrain.height(t7812, t7814);
    t7975 = !(t7813 > t7974);
    if t7975 {
    } else {
    }
    t7976 = if t7975 { t7813 } else { t7974 };
    t7977 = (t7812 - 0.0_f32);
    t7978 = (t7976 - 0.0_f32);
    t7979 = (t7814 - 0.0_f32);
    t7980 = (t7978 * 0.0_f32);
    t7981 = (t7977 * 0.0_f32);
    t7982 = (t7981 + t7980);
    t7983 = (t7979 * 0.0_f32);
    t7984 = (t7982 + t7983);
    t7985 = !(t7984 > 9.999999747378752e-05_f32);
    if t7985 {
    } else {
    }
    t8010 = terrain.height(t7827, t7829);
    t8011 = !(t7828 > t8010);
    if t8011 {
    } else {
    }
    t8012 = if t8011 { t7828 } else { t8010 };
    t8013 = (t7827 - 0.0_f32);
    t8014 = (t8012 - 0.0_f32);
    t8015 = (t7829 - 0.0_f32);
    t8016 = (t8014 * 0.0_f32);
    t8017 = (t8013 * 0.0_f32);
    t8018 = (t8017 + t8016);
    t8019 = (t8015 * 0.0_f32);
    t8020 = (t8018 + t8019);
    t8021 = !(t8020 > 9.999999747378752e-05_f32);
    if t8021 {
    } else {
    }
    t8046 = (axis[0] * 4.0_f32);
    t8047 = (axis[1] * 4.0_f32);
    t8048 = (axis[2] * 4.0_f32);
    t8049 = (t7750 * 0.4000000059604645_f32);
    t8050 = (t7751 * 0.4000000059604645_f32);
    t8051 = (t7747 * 0.4000000059604645_f32);
    t8052 = (t7740 * 1.5_f32);
    t8053 = (t7741 * 1.5_f32);
    t8054 = (t7742 * 1.5_f32);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 164,
        points: vec![
            [origin[0], water, origin[2]],
            [t8052, t8053, t8054],
            [t8049, t8050, t8051],
            [t8046, t8047, t8048],
        ],
    });
}

pub fn kind_17(
    kind: u8,
    terrain: &Terrain,
    origin: V3,
    axis: V3,
    water: f32,
    rng: &mut RandomState,
    out: &mut Vec<Primitive>,
) {
    let mut t8055: f32 = 0.0;
    let mut t8057: f32 = 0.0;
    let mut t8058: f32 = 0.0;
    let mut t8060: f32 = 0.0;
    let mut t8061: f32 = 0.0;
    let mut t8063: f32 = 0.0;
    let mut t8064: f32 = 0.0;
    let mut t8066: f32 = 0.0;
    let mut t8067: f32 = 0.0;
    let mut t8068: f32 = 0.0;
    let mut t8069: f32 = 0.0;
    let mut t8070: f32 = 0.0;
    let mut t8071: f32 = 0.0;
    let mut t8072: f32 = 0.0;
    let mut t8073: f32 = 0.0;
    let mut t8074: f32 = 0.0;
    let mut t8075: f32 = 0.0;
    let mut t8076: f32 = 0.0;
    let mut t8077: f32 = 0.0;
    let mut t8078: f32 = 0.0;
    let mut t8079: f32 = 0.0;
    let mut t8080: f32 = 0.0;
    let mut t8081: f32 = 0.0;
    let mut t8082: f32 = 0.0;
    let mut t8083: f32 = 0.0;
    let mut t8084: f32 = 0.0;
    let mut t8085: f32 = 0.0;
    let mut t8086: f32 = 0.0;
    let mut t8087: f32 = 0.0;
    let mut t8088: f32 = 0.0;
    let mut t8089: f32 = 0.0;
    let mut t8090: f32 = 0.0;
    let mut t8091: f32 = 0.0;
    let mut t8092: f32 = 0.0;
    let mut t8093: f32 = 0.0;
    let mut t8094: f32 = 0.0;
    let mut t8095: f32 = 0.0;
    let mut t8096: f32 = 0.0;
    let mut t8097: f32 = 0.0;
    let mut t8098: f32 = 0.0;
    let mut t8099: f32 = 0.0;
    let mut t8100: f32 = 0.0;
    let mut t8101: f32 = 0.0;
    let mut t8102: f32 = 0.0;
    let mut t8103: f32 = 0.0;
    let mut t8104: f32 = 0.0;
    let mut t8105: f32 = 0.0;
    let mut t8106: f32 = 0.0;
    let mut t8107: f32 = 0.0;
    let mut t8108: f32 = 0.0;
    let mut t8109: f32 = 0.0;
    let mut t8110: f32 = 0.0;
    let mut t8111: f32 = 0.0;
    let mut t8113: f32 = 0.0;
    let mut t8114: f32 = 0.0;
    let mut t8116: f32 = 0.0;
    let mut t8117: f32 = 0.0;
    let mut t8119: f32 = 0.0;
    let mut t8120: f32 = 0.0;
    let mut t8122: f32 = 0.0;
    let mut t8123: f32 = 0.0;
    let mut t8125: f32 = 0.0;
    let mut t8126: f32 = 0.0;
    let mut t8128: f32 = 0.0;
    let mut t8129: f32 = 0.0;
    let mut t8131: f32 = 0.0;
    let mut t8132: f32 = 0.0;
    let mut t8134: f32 = 0.0;
    let mut t8135: f32 = 0.0;
    let mut t8137: f32 = 0.0;
    let mut t8138: f32 = 0.0;
    let mut t8140: f32 = 0.0;
    let mut t8141: f32 = 0.0;
    let mut t8143: f32 = 0.0;
    let mut t8144: f32 = 0.0;
    let mut t8146: f32 = 0.0;
    let mut t8147: f32 = 0.0;
    let mut t8149: f32 = 0.0;
    let mut t8150: f32 = 0.0;
    let mut t8152: f32 = 0.0;
    let mut t8153: f32 = 0.0;
    let mut t8155: f32 = 0.0;
    let mut t8156: f32 = 0.0;
    let mut t8158: f32 = 0.0;
    let mut t8159: f32 = 0.0;
    let mut t8161: f32 = 0.0;
    let mut t8162: f32 = 0.0;
    let mut t8164: f32 = 0.0;
    let mut t8165: f32 = 0.0;
    let mut t8167: f32 = 0.0;
    let mut t8168: f32 = 0.0;
    let mut t8170: f32 = 0.0;
    let mut t8171: f32 = 0.0;
    let mut t8173: f32 = 0.0;
    let mut t8174: f32 = 0.0;
    let mut t8176: f32 = 0.0;
    let mut t8177: f32 = 0.0;
    let mut t8179: f32 = 0.0;
    let mut t8180: f32 = 0.0;
    let mut t8182: f32 = 0.0;
    let mut t8183: f32 = 0.0;
    let mut t8185: f32 = 0.0;
    let mut t8186: f32 = 0.0;
    let mut t8188: f32 = 0.0;
    let mut t8189: f32 = 0.0;
    let mut t8191: f32 = 0.0;
    let mut t8192: f32 = 0.0;
    let mut t8194: f32 = 0.0;
    let mut t8195: f32 = 0.0;
    let mut t8197: f32 = 0.0;
    let mut t8198: f32 = 0.0;
    let mut t8200: f32 = 0.0;
    let mut t8201: f32 = 0.0;
    let mut t8203: f32 = 0.0;
    let mut t8204: f32 = 0.0;
    let mut t8206: f32 = 0.0;
    let mut t8207: f32 = 0.0;
    let mut t8209: f32 = 0.0;
    let mut t8210: f32 = 0.0;
    let mut t8212: f32 = 0.0;
    let mut t8213: f32 = 0.0;
    let mut t8215: f32 = 0.0;
    let mut t8216: f32 = 0.0;
    let mut t8218: f32 = 0.0;
    let mut t8219: f32 = 0.0;
    let mut t8220: f32 = 0.0;
    let mut t8221: f32 = 0.0;
    let mut t8222: f32 = 0.0;
    let mut t8223: f32 = 0.0;
    let mut t8224: f32 = 0.0;
    let mut t8225: f32 = 0.0;
    let mut t8226: f32 = 0.0;
    let mut t8227: f32 = 0.0;
    let mut t8228: bool = false;
    let mut t8253: f32 = 0.0;
    let mut t8254: f32 = 0.0;
    let mut t8255: f32 = 0.0;
    let mut t8256: f32 = 0.0;
    let mut t8257: f32 = 0.0;
    let mut t8258: f32 = 0.0;
    let mut t8259: f32 = 0.0;
    let mut t8260: f32 = 0.0;
    let mut t8261: f32 = 0.0;
    let mut t8262: bool = false;
    let mut t8287: f32 = 0.0;
    let mut t8288: f32 = 0.0;
    let mut t8289: f32 = 0.0;
    let mut t8290: f32 = 0.0;
    let mut t8291: f32 = 0.0;
    let mut t8292: f32 = 0.0;
    let mut t8293: f32 = 0.0;
    let mut t8294: f32 = 0.0;
    let mut t8295: f32 = 0.0;
    let mut t8296: bool = false;
    let mut t8321: f32 = 0.0;
    let mut t8322: f32 = 0.0;
    let mut t8323: f32 = 0.0;
    let mut t8324: f32 = 0.0;
    let mut t8325: f32 = 0.0;
    let mut t8326: f32 = 0.0;
    let mut t8327: f32 = 0.0;
    let mut t8328: f32 = 0.0;
    let mut t8329: f32 = 0.0;
    let mut t8330: bool = false;
    let mut t8355: f32 = 0.0;
    let mut t8356: f32 = 0.0;
    let mut t8357: f32 = 0.0;
    let mut t8358: f32 = 0.0;
    let mut t8359: f32 = 0.0;
    let mut t8360: f32 = 0.0;
    let mut t8361: f32 = 0.0;
    let mut t8362: f32 = 0.0;
    let mut t8363: f32 = 0.0;
    let mut t8364: bool = false;
    let mut t8389: f32 = 0.0;
    let mut t8390: f32 = 0.0;
    let mut t8391: f32 = 0.0;
    let mut t8392: f32 = 0.0;
    let mut t8393: f32 = 0.0;
    let mut t8394: f32 = 0.0;
    let mut t8395: f32 = 0.0;
    let mut t8396: f32 = 0.0;
    let mut t8397: f32 = 0.0;
    let mut t8398: bool = false;
    let mut t8423: f32 = 0.0;
    let mut t8424: f32 = 0.0;
    let mut t8425: f32 = 0.0;
    let mut t8426: f32 = 0.0;
    let mut t8427: f32 = 0.0;
    let mut t8428: f32 = 0.0;
    let mut t8429: f32 = 0.0;
    let mut t8430: f32 = 0.0;
    let mut t8431: f32 = 0.0;
    let mut t8432: bool = false;
    let mut t8457: f32 = 0.0;
    let mut t8458: f32 = 0.0;
    let mut t8459: f32 = 0.0;
    let mut t8460: f32 = 0.0;
    let mut t8461: f32 = 0.0;
    let mut t8462: f32 = 0.0;
    let mut t8463: f32 = 0.0;
    let mut t8464: f32 = 0.0;
    let mut t8465: f32 = 0.0;
    let mut t8466: bool = false;
    let mut t8491: f32 = 0.0;
    let mut t8492: f32 = 0.0;
    let mut t8493: f32 = 0.0;
    let mut t8494: f32 = 0.0;
    let mut t8495: f32 = 0.0;
    let mut t8496: f32 = 0.0;
    let mut t8497: f32 = 0.0;
    let mut t8498: f32 = 0.0;
    let mut t8499: f32 = 0.0;
    let mut t8500: bool = false;
    let mut t8525: f32 = 0.0;
    let mut t8526: f32 = 0.0;
    let mut t8527: f32 = 0.0;
    let mut t8528: f32 = 0.0;
    let mut t8529: f32 = 0.0;
    let mut t8530: f32 = 0.0;
    let mut t8531: f32 = 0.0;
    let mut t8532: f32 = 0.0;
    let mut t8533: f32 = 0.0;
    let mut t8534: bool = false;
    let mut t8559: f32 = 0.0;
    let mut t8560: f32 = 0.0;
    let mut t8561: f32 = 0.0;
    let mut t8562: f32 = 0.0;
    let mut t8563: f32 = 0.0;
    let mut t8564: f32 = 0.0;
    let mut t8565: f32 = 0.0;
    let mut t8566: f32 = 0.0;
    let mut t8567: f32 = 0.0;
    let mut t8568: f32 = 0.0;
    let mut t8569: f32 = 0.0;
    let mut t8570: f32 = 0.0;
    let mut t8571: f32 = 0.0;
    let mut t8572: f32 = 0.0;
    let mut t8573: f32 = 0.0;
    let mut t8574: f32 = 0.0;
    let mut t8575: f32 = 0.0;
    let mut t8576: f32 = 0.0;
    let mut t8577: f32 = 0.0;
    let mut t8578: f32 = 0.0;
    let mut t8579: f32 = 0.0;
    let mut t8580: f32 = 0.0;
    let mut t8581: f32 = 0.0;
    let mut t8582: f32 = 0.0;
    let mut t8583: f32 = 0.0;
    let mut t8584: f32 = 0.0;
    let mut t8585: f32 = 0.0;
    let mut t8586: f32 = 0.0;
    let mut t8587: f32 = 0.0;
    let mut t8588: f32 = 0.0;
    let mut t8589: f32 = 0.0;
    let mut t8590: f32 = 0.0;
    let mut t8591: f32 = 0.0;
    let mut t8592: f32 = 0.0;
    let mut t8593: f32 = 0.0;
    let mut t8594: f32 = 0.0;
    let mut t8595: f32 = 0.0;
    let mut t8596: f32 = 0.0;
    let mut t8597: f32 = 0.0;
    let mut t8598: f32 = 0.0;
    let mut t8599: f32 = 0.0;
    let mut t8600: f32 = 0.0;
    let mut t8601: f32 = 0.0;
    let mut t8602: f32 = 0.0;
    let mut t8603: f32 = 0.0;
    let mut t8604: f32 = 0.0;
    let mut t8605: f32 = 0.0;
    let mut t8606: f32 = 0.0;
    let mut t8607: f32 = 0.0;
    let mut t8608: f32 = 0.0;
    let mut t8609: f32 = 0.0;
    let mut t8610: f32 = 0.0;
    let mut t8611: f32 = 0.0;
    let mut t8612: f32 = 0.0;
    let mut t8613: f32 = 0.0;
    let mut t8614: f32 = 0.0;
    let mut t8615: f32 = 0.0;
    let mut t8616: f32 = 0.0;
    let mut t8617: f32 = 0.0;
    let mut t8618: f32 = 0.0;
    let mut t8619: f32 = 0.0;
    let mut t8620: f32 = 0.0;
    let mut t8621: f32 = 0.0;
    let mut t8622: f32 = 0.0;
    let mut t8623: f32 = 0.0;
    let mut t8624: f32 = 0.0;
    let mut t8625: f32 = 0.0;
    let mut t8626: f32 = 0.0;
    let mut t8627: f32 = 0.0;
    let mut t8628: f32 = 0.0;
    let mut t8629: f32 = 0.0;
    let mut t8630: f32 = 0.0;
    let mut t8631: f32 = 0.0;
    let mut t8632: f32 = 0.0;
    let mut t8633: f32 = 0.0;
    let mut t8634: f32 = 0.0;
    let mut t8635: f32 = 0.0;
    let mut t8636: f32 = 0.0;
    let mut t8637: f32 = 0.0;
    let mut t8638: f32 = 0.0;
    let mut t8639: f32 = 0.0;
    let mut t8640: f32 = 0.0;
    let mut t8641: f32 = 0.0;
    let mut t8642: f32 = 0.0;
    let mut t8643: f32 = 0.0;
    let mut t8644: f32 = 0.0;
    let mut t8645: f32 = 0.0;
    let mut t8646: f32 = 0.0;
    let mut t8647: f32 = 0.0;
    let mut t8648: f32 = 0.0;
    let mut t8649: f32 = 0.0;
    let mut t8650: f32 = 0.0;
    let mut t8651: f32 = 0.0;
    let mut t8652: f32 = 0.0;
    let mut t8653: f32 = 0.0;
    let mut t8654: f32 = 0.0;
    let mut t8655: f32 = 0.0;
    let mut t8656: f32 = 0.0;
    let mut t8657: f32 = 0.0;
    let mut t8658: f32 = 0.0;
    let mut t8659: f32 = 0.0;
    let mut t8660: f32 = 0.0;
    let mut t8661: f32 = 0.0;
    let mut t8662: f32 = 0.0;
    let mut t8663: f32 = 0.0;
    let mut t8664: f32 = 0.0;
    let mut t8665: f32 = 0.0;
    let mut t8666: f32 = 0.0;
    let mut t8667: f32 = 0.0;
    let mut t8668: f32 = 0.0;
    let mut t8669: f32 = 0.0;
    let mut t8670: f32 = 0.0;
    let mut t8671: f32 = 0.0;
    let mut t8672: f32 = 0.0;
    let mut t8673: f32 = 0.0;
    let mut t8674: f32 = 0.0;
    let mut t8675: f32 = 0.0;
    let mut t8676: f32 = 0.0;
    let mut t8677: f32 = 0.0;
    let mut t8678: f32 = 0.0;
    let mut t8679: f32 = 0.0;
    let mut t8680: f32 = 0.0;
    let mut t8681: f32 = 0.0;
    let mut t8682: f32 = 0.0;
    let mut t8683: f32 = 0.0;
    let mut t8684: f32 = 0.0;
    let mut t8685: f32 = 0.0;
    let mut t8686: f32 = 0.0;
    let mut t8687: f32 = 0.0;
    let mut t8688: f32 = 0.0;
    let mut t8689: f32 = 0.0;
    let mut t8690: f32 = 0.0;
    let mut t8691: f32 = 0.0;
    let mut t8692: f32 = 0.0;
    let mut t8693: f32 = 0.0;
    let mut t8694: f32 = 0.0;
    let mut t8695: f32 = 0.0;
    let mut t8696: f32 = 0.0;
    let mut t8697: f32 = 0.0;
    let mut t8698: f32 = 0.0;
    let mut t8699: f32 = 0.0;
    let mut t8700: f32 = 0.0;
    let mut t8701: f32 = 0.0;
    let mut t8702: f32 = 0.0;
    let mut t8703: f32 = 0.0;
    let mut t8704: f32 = 0.0;
    let mut t8705: f32 = 0.0;
    let mut t8706: f32 = 0.0;
    let mut t8707: f32 = 0.0;
    let mut t8708: f32 = 0.0;
    let mut t8709: f32 = 0.0;
    let mut t8710: f32 = 0.0;
    let mut t8711: f32 = 0.0;
    let mut t8712: f32 = 0.0;
    let mut t8713: f32 = 0.0;
    let mut t8714: f32 = 0.0;
    let mut t8715: f32 = 0.0;
    let mut t8716: f32 = 0.0;
    let mut t8717: f32 = 0.0;
    let mut t8718: f32 = 0.0;
    let mut t8719: f32 = 0.0;
    let mut t8720: f32 = 0.0;
    let mut t8721: f32 = 0.0;
    let mut t8722: f32 = 0.0;
    let mut t8723: f32 = 0.0;
    let mut t8724: f32 = 0.0;
    let mut t8725: f32 = 0.0;
    let mut t8726: f32 = 0.0;
    let mut t8727: f32 = 0.0;
    let mut t8728: f32 = 0.0;
    let mut t8729: f32 = 0.0;
    let mut t8730: f32 = 0.0;
    let mut t8731: f32 = 0.0;
    let mut t8732: bool = false;
    let mut t8753: f32 = 0.0;
    let mut t8754: f32 = 0.0;
    let mut t8755: f32 = 0.0;
    let mut t8756: f32 = 0.0;
    let mut t8757: f32 = 0.0;
    let mut t8758: bool = false;
    let mut t8779: f32 = 0.0;
    let mut t8780: f32 = 0.0;
    let mut t8781: f32 = 0.0;
    let mut t8782: f32 = 0.0;
    let mut t8783: f32 = 0.0;
    let mut t8784: bool = false;
    let mut t8805: f32 = 0.0;
    let mut t8806: f32 = 0.0;
    let mut t8807: f32 = 0.0;
    let mut t8808: f32 = 0.0;
    let mut t8809: f32 = 0.0;
    let mut t8810: bool = false;
    let mut t8831: f32 = 0.0;
    let mut t8832: f32 = 0.0;
    let mut t8833: f32 = 0.0;
    let mut t8834: f32 = 0.0;
    let mut t8835: f32 = 0.0;
    let mut t8836: bool = false;
    let mut t8858: f32 = 0.0;
    let mut t8859: f32 = 0.0;
    let mut t8860: f32 = 0.0;
    let mut t8861: f32 = 0.0;
    let mut t8862: f32 = 0.0;
    let mut t8863: bool = false;
    let mut t8884: f32 = 0.0;
    let mut t8885: f32 = 0.0;
    let mut t8886: f32 = 0.0;
    let mut t8887: f32 = 0.0;
    let mut t8888: f32 = 0.0;
    let mut t8889: bool = false;
    let mut t8910: f32 = 0.0;
    let mut t8911: f32 = 0.0;
    let mut t8912: f32 = 0.0;
    let mut t8913: f32 = 0.0;
    let mut t8914: f32 = 0.0;
    let mut t8915: bool = false;
    let mut t8938: f32 = 0.0;
    let mut t8939: f32 = 0.0;
    let mut t8940: f32 = 0.0;
    let mut t8941: f32 = 0.0;
    let mut t8942: f32 = 0.0;
    let mut t8943: f32 = 0.0;
    let mut t8944: f32 = 0.0;
    let mut t8945: f32 = 0.0;
    let mut t8946: f32 = 0.0;
    let mut t8947: f32 = 0.0;
    let mut t8948: f32 = 0.0;
    let mut t8949: f32 = 0.0;
    let mut t8950: f32 = 0.0;
    let mut t8951: f32 = 0.0;
    let mut t8952: f32 = 0.0;
    let mut t8953: f32 = 0.0;
    let mut t8954: f32 = 0.0;
    let mut t8955: f32 = 0.0;
    let mut t8956: f32 = 0.0;
    let mut t8957: f32 = 0.0;
    let mut t8958: f32 = 0.0;
    let mut t8959: f32 = 0.0;
    let mut t8960: f32 = 0.0;
    let mut t8961: f32 = 0.0;
    let mut t8962: f32 = 0.0;
    let mut t8963: f32 = 0.0;
    let mut t8964: f32 = 0.0;
    let mut t8965: f32 = 0.0;
    let mut t8966: f32 = 0.0;
    let mut t8967: f32 = 0.0;
    let mut t8968: f32 = 0.0;
    let mut t8969: f32 = 0.0;
    let mut t8970: f32 = 0.0;
    let mut t8971: f32 = 0.0;
    let mut t8972: f32 = 0.0;
    let mut t8973: f32 = 0.0;
    let mut t8974: f32 = 0.0;
    let mut t8975: f32 = 0.0;
    let mut t8976: f32 = 0.0;
    let mut t8977: f32 = 0.0;
    let mut t8978: f32 = 0.0;
    let mut t8979: f32 = 0.0;
    let mut t8980: f32 = 0.0;
    let mut t8981: f32 = 0.0;
    let mut t8982: f32 = 0.0;
    let mut t8983: f32 = 0.0;
    let mut t8984: f32 = 0.0;
    let mut t8985: f32 = 0.0;
    let mut t8986: f32 = 0.0;
    let mut t8987: f32 = 0.0;
    let mut t8988: f32 = 0.0;
    let mut t8989: f32 = 0.0;
    let mut t8990: f32 = 0.0;
    let mut t8991: f32 = 0.0;
    let mut t8992: f32 = 0.0;
    let mut t8993: f32 = 0.0;
    let mut t8994: f32 = 0.0;
    let mut t8995: f32 = 0.0;
    let mut t8996: f32 = 0.0;
    let mut t8997: f32 = 0.0;
    let mut t8998: f32 = 0.0;
    let mut t8999: f32 = 0.0;
    let mut t9000: f32 = 0.0;
    let mut t9001: f32 = 0.0;
    let mut t9002: f32 = 0.0;
    let mut t9003: f32 = 0.0;
    let mut t9004: f32 = 0.0;
    let mut t9005: f32 = 0.0;
    let mut t9006: f32 = 0.0;
    let mut t9007: f32 = 0.0;
    let mut t9008: f32 = 0.0;
    let mut t9009: f32 = 0.0;
    let mut t9010: f32 = 0.0;
    let mut t9011: f32 = 0.0;
    let mut t9012: f32 = 0.0;
    let mut t9013: f32 = 0.0;
    let mut t9014: f32 = 0.0;
    let mut t9015: f32 = 0.0;
    let mut t9016: f32 = 0.0;
    let mut t9017: f32 = 0.0;
    let mut t9018: f32 = 0.0;
    let mut t9019: f32 = 0.0;
    let mut t9020: f32 = 0.0;
    let mut t9021: f32 = 0.0;
    let mut t9022: f32 = 0.0;
    let mut t9023: f32 = 0.0;
    let mut t9024: f32 = 0.0;
    let mut t9025: f32 = 0.0;
    let mut t9026: f32 = 0.0;
    let mut t9027: f32 = 0.0;
    let mut t9028: f32 = 0.0;
    let mut t9029: f32 = 0.0;
    let mut t9030: f32 = 0.0;
    let mut t9031: f32 = 0.0;
    let mut t9032: f32 = 0.0;
    let mut t9033: f32 = 0.0;
    let mut t9034: f32 = 0.0;
    let mut t9035: f32 = 0.0;
    let mut t9036: f32 = 0.0;
    let mut t9037: f32 = 0.0;
    let mut t9038: f32 = 0.0;
    let mut t9039: f32 = 0.0;
    let mut t9040: f32 = 0.0;
    let mut t9041: f32 = 0.0;
    let mut t9042: f32 = 0.0;
    let mut t9043: f32 = 0.0;
    let mut t9044: f32 = 0.0;
    let mut t9045: f32 = 0.0;
    let mut t9046: f32 = 0.0;
    let mut t9047: f32 = 0.0;
    let mut t9048: f32 = 0.0;
    let mut t9049: f32 = 0.0;
    let mut t9050: f32 = 0.0;
    let mut t9051: f32 = 0.0;
    let mut t9052: f32 = 0.0;
    let mut t9053: f32 = 0.0;
    let mut t9054: f32 = 0.0;
    let mut t9055: f32 = 0.0;
    let mut t9056: f32 = 0.0;
    let mut t9057: f32 = 0.0;
    let mut t9058: f32 = 0.0;
    let mut t9059: f32 = 0.0;
    let mut t9060: f32 = 0.0;
    let mut t9061: f32 = 0.0;
    let mut t9062: f32 = 0.0;
    let mut t9063: f32 = 0.0;
    let mut t9064: f32 = 0.0;
    let mut t9065: f32 = 0.0;
    let mut t9066: f32 = 0.0;
    let mut t9067: f32 = 0.0;
    let mut t9068: f32 = 0.0;
    let mut t9069: f32 = 0.0;
    let mut t9070: f32 = 0.0;
    let mut t9071: f32 = 0.0;
    let mut t9072: f32 = 0.0;
    let mut t9073: f32 = 0.0;
    let mut t9074: f32 = 0.0;
    let mut t9075: f32 = 0.0;
    let mut t9076: f32 = 0.0;
    let mut t9077: f32 = 0.0;
    let mut t9078: f32 = 0.0;
    let mut t9079: f32 = 0.0;
    let mut t9080: f32 = 0.0;
    let mut t9081: f32 = 0.0;
    let mut t9082: f32 = 0.0;
    let mut t9083: f32 = 0.0;
    let mut t9084: f32 = 0.0;
    let mut t9085: f32 = 0.0;
    let mut t9086: f32 = 0.0;
    let mut t9087: f32 = 0.0;
    let mut t9088: f32 = 0.0;
    let mut t9089: f32 = 0.0;
    let mut t9090: f32 = 0.0;
    let mut t9091: f32 = 0.0;
    let mut t9092: f32 = 0.0;
    let mut t9093: f32 = 0.0;
    let mut t9094: f32 = 0.0;
    let mut t9095: f32 = 0.0;
    let mut t9096: f32 = 0.0;
    let mut t9097: f32 = 0.0;
    let mut t9098: f32 = 0.0;
    let mut t9099: f32 = 0.0;
    let mut t9100: f32 = 0.0;
    let mut t9101: f32 = 0.0;
    let mut t9102: f32 = 0.0;
    let mut t9103: f32 = 0.0;
    let mut t9104: f32 = 0.0;
    let mut t9105: f32 = 0.0;
    let mut t9106: f32 = 0.0;
    let mut t9107: f32 = 0.0;
    let mut t9108: f32 = 0.0;
    let mut t9109: f32 = 0.0;
    let mut t9110: f32 = 0.0;
    let mut t9111: f32 = 0.0;
    let mut t9112: f32 = 0.0;
    let mut t9113: f32 = 0.0;
    let mut t9114: f32 = 0.0;
    let mut t9115: f32 = 0.0;
    let mut t9116: f32 = 0.0;
    let mut t9117: f32 = 0.0;
    let mut t9118: f32 = 0.0;
    let mut t9119: f32 = 0.0;
    let mut t9120: f32 = 0.0;
    let mut t9121: f32 = 0.0;
    let mut t9122: f32 = 0.0;
    let mut t9123: f32 = 0.0;
    let mut t9124: f32 = 0.0;
    let mut t9125: f32 = 0.0;
    let mut t9126: f32 = 0.0;
    let mut t9127: f32 = 0.0;
    let mut t9128: f32 = 0.0;
    let mut t9129: f32 = 0.0;
    let mut t9130: f32 = 0.0;
    let mut t9131: f32 = 0.0;
    let mut t9132: f32 = 0.0;
    let mut t9133: f32 = 0.0;
    let mut t9134: f32 = 0.0;
    let mut t9135: f32 = 0.0;
    let mut t9136: f32 = 0.0;
    let mut t9137: f32 = 0.0;
    let mut t9138: f32 = 0.0;
    let mut t9139: f32 = 0.0;
    let mut t9140: f32 = 0.0;
    let mut t9141: f32 = 0.0;
    let mut t9142: f32 = 0.0;
    let mut t9143: f32 = 0.0;
    let mut t9144: f32 = 0.0;
    let mut t9145: f32 = 0.0;
    let mut t9146: f32 = 0.0;
    let mut t9147: f32 = 0.0;
    let mut t9148: f32 = 0.0;
    let mut t9149: f32 = 0.0;
    let mut t9150: f32 = 0.0;
    let mut t9151: f32 = 0.0;
    let mut t9152: f32 = 0.0;
    let mut t9153: f32 = 0.0;
    let mut t9154: f32 = 0.0;
    let mut t9155: f32 = 0.0;
    let mut t9156: f32 = 0.0;
    let mut t9157: f32 = 0.0;
    let mut t9158: f32 = 0.0;
    let mut t9159: f32 = 0.0;
    let mut t9160: f32 = 0.0;
    let mut t9161: f32 = 0.0;
    let mut t9162: f32 = 0.0;
    let mut t9163: f32 = 0.0;
    let mut t9164: f32 = 0.0;
    let mut t9165: f32 = 0.0;
    let mut t9166: f32 = 0.0;
    let mut t9167: f32 = 0.0;
    let mut t9168: f32 = 0.0;
    let mut t9169: f32 = 0.0;
    let mut t9170: f32 = 0.0;
    let mut t9171: f32 = 0.0;
    let mut t9172: f32 = 0.0;
    let mut t9173: f32 = 0.0;
    let mut t9174: f32 = 0.0;
    let mut t9175: f32 = 0.0;
    let mut t9176: f32 = 0.0;
    let mut t9177: f32 = 0.0;
    let mut t9178: f32 = 0.0;
    let mut t9179: f32 = 0.0;
    let mut t9180: f32 = 0.0;
    let mut t9181: f32 = 0.0;
    let mut t9182: f32 = 0.0;
    let mut t9183: f32 = 0.0;
    let mut t9184: f32 = 0.0;
    let mut t9185: f32 = 0.0;
    let mut t9186: f32 = 0.0;
    let mut t9187: f32 = 0.0;
    let mut t9188: f32 = 0.0;
    let mut t9189: f32 = 0.0;
    let mut t9190: f32 = 0.0;
    let mut t9191: f32 = 0.0;
    let mut t9192: f32 = 0.0;
    let mut t9193: f32 = 0.0;
    let mut t9194: f32 = 0.0;
    let mut t9195: f32 = 0.0;
    t8055 = (axis[0] * 16.0_f32);
    t8057 = (axis[2] * 16.0_f32);
    t8058 = (t8055 + origin[0]);
    t8060 = (t8057 + origin[2]);
    t8061 = (axis[0] * 16.0_f32);
    t8063 = (axis[2] * 16.0_f32);
    t8064 = (origin[0] - t8061);
    t8066 = (origin[2] - t8063);
    t8067 = terrain.height(t8058, t8060);
    t8068 = terrain.height(t8064, t8066);
    t8069 = (t8067 - t8068);
    t8070 = (t8069 * 0.03125_f32);
    t8071 = (t8070 * t8070);
    t8072 = (axis[0] * axis[0]);
    t8073 = (axis[2] * axis[2]);
    t8074 = (t8071 + t8072);
    t8075 = (t8074 + t8073);
    t8076 = sqrt(t8075);
    t8077 = (t8076 + 0.0010000000474974513_f32);
    t8078 = (axis[0] / t8077);
    t8079 = (t8070 / t8077);
    t8080 = (axis[2] / t8077);
    t8081 = (t8068 + t8067);
    t8082 = (t8081 * 0.5_f32);
    t8083 = (t8079 * 0.0_f32);
    t8084 = (t8078 * 1.0_f32);
    t8085 = (0.0_f32 * t8078);
    t8086 = (t8083 - t8084);
    t8087 = (0.0_f32 * t8079);
    t8088 = (t8080 * 0.0_f32);
    t8089 = (t8080 * 1.0_f32);
    t8090 = (t8085 - t8088);
    t8091 = (t8089 - t8087);
    t8092 = (t8091 * t8091);
    t8093 = (t8090 * t8090);
    t8094 = (t8093 + t8092);
    t8095 = (t8086 * t8086);
    t8096 = (t8094 + t8095);
    t8097 = sqrt(t8096);
    t8098 = (t8097 + 0.0010000000474974513_f32);
    t8099 = (t8091 / t8098);
    t8100 = (t8090 / t8098);
    t8101 = (t8086 / t8098);
    t8102 = (t8100 * t8078);
    t8103 = (t8099 * t8079);
    t8104 = (t8099 * t8080);
    t8105 = (t8100 * t8080);
    t8106 = (t8102 - t8103);
    t8107 = (t8101 * t8079);
    t8108 = (t8101 * t8078);
    t8109 = (t8107 - t8105);
    t8110 = (t8104 - t8108);
    t8111 = (t8078 * 15.0_f32);
    t8113 = (t8080 * 15.0_f32);
    t8114 = (t8099 * 6.0_f32);
    t8116 = (t8101 * 6.0_f32);
    t8117 = (t8114 + origin[0]);
    t8119 = (t8116 + origin[2]);
    t8120 = (t8111 + t8117);
    t8122 = (t8113 + t8119);
    t8123 = (t8078 * 15.0_f32);
    t8125 = (t8080 * 15.0_f32);
    t8126 = (t8099 * 6.0_f32);
    t8128 = (t8101 * 6.0_f32);
    t8129 = (origin[0] - t8126);
    t8131 = (origin[2] - t8128);
    t8132 = (t8123 + t8129);
    t8134 = (t8125 + t8131);
    t8135 = (t8078 * 8.0_f32);
    t8137 = (t8080 * 8.0_f32);
    t8138 = (t8099 * 6.0_f32);
    t8140 = (t8101 * 6.0_f32);
    t8141 = (t8138 + origin[0]);
    t8143 = (t8140 + origin[2]);
    t8144 = (t8135 + t8141);
    t8146 = (t8137 + t8143);
    t8147 = (t8078 * 8.0_f32);
    t8149 = (t8080 * 8.0_f32);
    t8150 = (t8099 * 6.0_f32);
    t8152 = (t8101 * 6.0_f32);
    t8153 = (origin[0] - t8150);
    t8155 = (origin[2] - t8152);
    t8156 = (t8147 + t8153);
    t8158 = (t8149 + t8155);
    t8159 = (t8099 * 6.0_f32);
    t8161 = (t8101 * 6.0_f32);
    t8162 = (t8159 + origin[0]);
    t8164 = (t8161 + origin[2]);
    t8165 = (t8099 * 6.0_f32);
    t8167 = (t8101 * 6.0_f32);
    t8168 = (origin[0] - t8165);
    t8170 = (origin[2] - t8167);
    t8171 = (t8078 * 8.0_f32);
    t8173 = (t8080 * 8.0_f32);
    t8174 = (t8099 * 6.0_f32);
    t8176 = (t8101 * 6.0_f32);
    t8177 = (t8174 + origin[0]);
    t8179 = (t8176 + origin[2]);
    t8180 = (t8177 - t8171);
    t8182 = (t8179 - t8173);
    t8183 = (t8078 * 8.0_f32);
    t8185 = (t8080 * 8.0_f32);
    t8186 = (t8099 * 6.0_f32);
    t8188 = (t8101 * 6.0_f32);
    t8189 = (origin[0] - t8186);
    t8191 = (origin[2] - t8188);
    t8192 = (t8189 - t8183);
    t8194 = (t8191 - t8185);
    t8195 = (t8078 * 15.0_f32);
    t8197 = (t8080 * 15.0_f32);
    t8198 = (t8099 * 6.0_f32);
    t8200 = (t8101 * 6.0_f32);
    t8201 = (t8198 + origin[0]);
    t8203 = (t8200 + origin[2]);
    t8204 = (t8201 - t8195);
    t8206 = (t8203 - t8197);
    t8207 = (t8078 * 15.0_f32);
    t8209 = (t8080 * 15.0_f32);
    t8210 = (t8099 * 6.0_f32);
    t8212 = (t8101 * 6.0_f32);
    t8213 = (origin[0] - t8210);
    t8215 = (origin[2] - t8212);
    t8216 = (t8213 - t8207);
    t8218 = (t8215 - t8209);
    t8219 = terrain.height(t8120, t8122);
    t8220 = (t8120 - 0.0_f32);
    t8221 = (t8219 - 0.0_f32);
    t8222 = (t8122 - 0.0_f32);
    t8223 = (t8221 * 0.0_f32);
    t8224 = (t8220 * 0.0_f32);
    t8225 = (t8223 + t8224);
    t8226 = (t8222 * 0.0_f32);
    t8227 = (t8225 + t8226);
    t8228 = !(t8227 > 9.999999747378752e-05_f32);
    if t8228 {
    } else {
    }
    t8253 = terrain.height(t8132, t8134);
    t8254 = (t8132 - 0.0_f32);
    t8255 = (t8253 - 0.0_f32);
    t8256 = (t8134 - 0.0_f32);
    t8257 = (t8255 * 0.0_f32);
    t8258 = (t8254 * 0.0_f32);
    t8259 = (t8257 + t8258);
    t8260 = (t8256 * 0.0_f32);
    t8261 = (t8259 + t8260);
    t8262 = !(t8261 > 9.999999747378752e-05_f32);
    if t8262 {
    } else {
    }
    t8287 = terrain.height(t8144, t8146);
    t8288 = (t8144 - 0.0_f32);
    t8289 = (t8287 - 0.0_f32);
    t8290 = (t8146 - 0.0_f32);
    t8291 = (t8289 * 0.0_f32);
    t8292 = (t8288 * 0.0_f32);
    t8293 = (t8291 + t8292);
    t8294 = (t8290 * 0.0_f32);
    t8295 = (t8293 + t8294);
    t8296 = !(t8295 > 9.999999747378752e-05_f32);
    if t8296 {
    } else {
    }
    t8321 = terrain.height(t8156, t8158);
    t8322 = (t8156 - 0.0_f32);
    t8323 = (t8321 - 0.0_f32);
    t8324 = (t8158 - 0.0_f32);
    t8325 = (t8323 * 0.0_f32);
    t8326 = (t8322 * 0.0_f32);
    t8327 = (t8325 + t8326);
    t8328 = (t8324 * 0.0_f32);
    t8329 = (t8327 + t8328);
    t8330 = !(t8329 > 9.999999747378752e-05_f32);
    if t8330 {
    } else {
    }
    t8355 = terrain.height(t8162, t8164);
    t8356 = (t8162 - 0.0_f32);
    t8357 = (t8355 - 0.0_f32);
    t8358 = (t8164 - 0.0_f32);
    t8359 = (t8357 * 0.0_f32);
    t8360 = (t8356 * 0.0_f32);
    t8361 = (t8359 + t8360);
    t8362 = (t8358 * 0.0_f32);
    t8363 = (t8361 + t8362);
    t8364 = !(t8363 > 9.999999747378752e-05_f32);
    if t8364 {
    } else {
    }
    t8389 = terrain.height(t8168, t8170);
    t8390 = (t8168 - 0.0_f32);
    t8391 = (t8389 - 0.0_f32);
    t8392 = (t8170 - 0.0_f32);
    t8393 = (t8391 * 0.0_f32);
    t8394 = (t8390 * 0.0_f32);
    t8395 = (t8393 + t8394);
    t8396 = (t8392 * 0.0_f32);
    t8397 = (t8395 + t8396);
    t8398 = !(t8397 > 9.999999747378752e-05_f32);
    if t8398 {
    } else {
    }
    t8423 = terrain.height(t8180, t8182);
    t8424 = (t8180 - 0.0_f32);
    t8425 = (t8423 - 0.0_f32);
    t8426 = (t8182 - 0.0_f32);
    t8427 = (t8425 * 0.0_f32);
    t8428 = (t8424 * 0.0_f32);
    t8429 = (t8427 + t8428);
    t8430 = (t8426 * 0.0_f32);
    t8431 = (t8429 + t8430);
    t8432 = !(t8431 > 9.999999747378752e-05_f32);
    if t8432 {
    } else {
    }
    t8457 = terrain.height(t8192, t8194);
    t8458 = (t8192 - 0.0_f32);
    t8459 = (t8457 - 0.0_f32);
    t8460 = (t8194 - 0.0_f32);
    t8461 = (t8459 * 0.0_f32);
    t8462 = (t8458 * 0.0_f32);
    t8463 = (t8461 + t8462);
    t8464 = (t8460 * 0.0_f32);
    t8465 = (t8463 + t8464);
    t8466 = !(t8465 > 9.999999747378752e-05_f32);
    if t8466 {
    } else {
    }
    t8491 = terrain.height(t8204, t8206);
    t8492 = (t8204 - 0.0_f32);
    t8493 = (t8491 - 0.0_f32);
    t8494 = (t8206 - 0.0_f32);
    t8495 = (t8493 * 0.0_f32);
    t8496 = (t8492 * 0.0_f32);
    t8497 = (t8495 + t8496);
    t8498 = (t8494 * 0.0_f32);
    t8499 = (t8497 + t8498);
    t8500 = !(t8499 > 9.999999747378752e-05_f32);
    if t8500 {
    } else {
    }
    t8525 = terrain.height(t8216, t8218);
    t8526 = (t8216 - 0.0_f32);
    t8527 = (t8525 - 0.0_f32);
    t8528 = (t8218 - 0.0_f32);
    t8529 = (t8527 * 0.0_f32);
    t8530 = (t8526 * 0.0_f32);
    t8531 = (t8529 + t8530);
    t8532 = (t8528 * 0.0_f32);
    t8533 = (t8531 + t8532);
    t8534 = !(t8533 > 9.999999747378752e-05_f32);
    if t8534 {
    } else {
    }
    t8559 = (t8109 * 2.5_f32);
    t8560 = (t8110 * 2.5_f32);
    t8561 = (t8106 * 2.5_f32);
    t8562 = (t8099 * 6.0_f32);
    t8563 = (t8100 * 6.0_f32);
    t8564 = (t8101 * 6.0_f32);
    t8565 = (t8078 * 8.0_f32);
    t8566 = (t8079 * 8.0_f32);
    t8567 = (t8080 * 8.0_f32);
    t8568 = (t8565 + origin[0]);
    t8569 = (t8566 + t8082);
    t8570 = (t8567 + origin[2]);
    t8571 = (t8562 + t8568);
    t8572 = (t8563 + t8569);
    t8573 = (t8564 + t8570);
    t8574 = (t8559 + t8571);
    t8575 = (t8560 + t8572);
    t8576 = (t8561 + t8573);
    t8577 = (t8574 - 0.0_f32);
    t8578 = (t8575 - 0.0_f32);
    t8579 = (t8576 - 0.0_f32);
    t8580 = (t8109 * 2.5_f32);
    t8581 = (t8110 * 2.5_f32);
    t8582 = (t8106 * 2.5_f32);
    t8583 = (t8099 * 6.0_f32);
    t8584 = (t8100 * 6.0_f32);
    t8585 = (t8101 * 6.0_f32);
    t8586 = (t8078 * 8.0_f32);
    t8587 = (t8079 * 8.0_f32);
    t8588 = (t8080 * 8.0_f32);
    t8589 = (t8586 + origin[0]);
    t8590 = (t8587 + t8082);
    t8591 = (t8588 + origin[2]);
    t8592 = (t8589 - t8583);
    t8593 = (t8590 - t8584);
    t8594 = (t8591 - t8585);
    t8595 = (t8580 + t8592);
    t8596 = (t8581 + t8593);
    t8597 = (t8582 + t8594);
    t8598 = (t8595 - 0.0_f32);
    t8599 = (t8596 - 0.0_f32);
    t8600 = (t8597 - 0.0_f32);
    t8601 = (t8109 * 2.5_f32);
    t8602 = (t8110 * 2.5_f32);
    t8603 = (t8106 * 2.5_f32);
    t8604 = (t8099 * 6.0_f32);
    t8605 = (t8100 * 6.0_f32);
    t8606 = (t8101 * 6.0_f32);
    t8607 = (t8078 * 8.0_f32);
    t8608 = (t8079 * 8.0_f32);
    t8609 = (t8080 * 8.0_f32);
    t8610 = (origin[0] - t8607);
    t8611 = (t8082 - t8608);
    t8612 = (origin[2] - t8609);
    t8613 = (t8604 + t8610);
    t8614 = (t8605 + t8611);
    t8615 = (t8606 + t8612);
    t8616 = (t8601 + t8613);
    t8617 = (t8602 + t8614);
    t8618 = (t8603 + t8615);
    t8619 = (t8616 - 0.0_f32);
    t8620 = (t8617 - 0.0_f32);
    t8621 = (t8618 - 0.0_f32);
    t8622 = (t8109 * 2.5_f32);
    t8623 = (t8110 * 2.5_f32);
    t8624 = (t8106 * 2.5_f32);
    t8625 = (t8099 * 6.0_f32);
    t8626 = (t8100 * 6.0_f32);
    t8627 = (t8101 * 6.0_f32);
    t8628 = (t8078 * 8.0_f32);
    t8629 = (t8079 * 8.0_f32);
    t8630 = (t8080 * 8.0_f32);
    t8631 = (origin[0] - t8628);
    t8632 = (t8082 - t8629);
    t8633 = (origin[2] - t8630);
    t8634 = (t8631 - t8625);
    t8635 = (t8632 - t8626);
    t8636 = (t8633 - t8627);
    t8637 = (t8622 + t8634);
    t8638 = (t8623 + t8635);
    t8639 = (t8624 + t8636);
    t8640 = (t8637 - 0.0_f32);
    t8641 = (t8638 - 0.0_f32);
    t8642 = (t8639 - 0.0_f32);
    t8643 = (t8109 * 1.25_f32);
    t8644 = (t8110 * 1.25_f32);
    t8645 = (t8106 * 1.25_f32);
    t8646 = (t8099 * 6.0_f32);
    t8647 = (t8100 * 6.0_f32);
    t8648 = (t8101 * 6.0_f32);
    t8649 = (t8078 * 20.0_f32);
    t8650 = (t8079 * 20.0_f32);
    t8651 = (t8080 * 20.0_f32);
    t8652 = (t8649 + origin[0]);
    t8653 = (t8650 + t8082);
    t8654 = (t8651 + origin[2]);
    t8655 = (t8646 + t8652);
    t8656 = (t8647 + t8653);
    t8657 = (t8648 + t8654);
    t8658 = (t8655 - t8643);
    t8659 = (t8656 - t8644);
    t8660 = (t8657 - t8645);
    t8661 = (t8658 - 0.0_f32);
    t8662 = (t8659 - 0.0_f32);
    t8663 = (t8660 - 0.0_f32);
    t8664 = (t8109 * 1.25_f32);
    t8665 = (t8110 * 1.25_f32);
    t8666 = (t8106 * 1.25_f32);
    t8667 = (t8099 * 6.0_f32);
    t8668 = (t8100 * 6.0_f32);
    t8669 = (t8101 * 6.0_f32);
    t8670 = (t8078 * 20.0_f32);
    t8671 = (t8079 * 20.0_f32);
    t8672 = (t8080 * 20.0_f32);
    t8673 = (t8670 + origin[0]);
    t8674 = (t8671 + t8082);
    t8675 = (t8672 + origin[2]);
    t8676 = (t8673 - t8667);
    t8677 = (t8674 - t8668);
    t8678 = (t8675 - t8669);
    t8679 = (t8676 - t8664);
    t8680 = (t8677 - t8665);
    t8681 = (t8678 - t8666);
    t8682 = (t8679 - 0.0_f32);
    t8683 = (t8680 - 0.0_f32);
    t8684 = (t8681 - 0.0_f32);
    t8685 = (t8109 * 1.25_f32);
    t8686 = (t8110 * 1.25_f32);
    t8687 = (t8106 * 1.25_f32);
    t8688 = (t8099 * 6.0_f32);
    t8689 = (t8100 * 6.0_f32);
    t8690 = (t8101 * 6.0_f32);
    t8691 = (t8078 * 20.0_f32);
    t8692 = (t8079 * 20.0_f32);
    t8693 = (t8080 * 20.0_f32);
    t8694 = (origin[0] - t8691);
    t8695 = (t8082 - t8692);
    t8696 = (origin[2] - t8693);
    t8697 = (t8688 + t8694);
    t8698 = (t8689 + t8695);
    t8699 = (t8690 + t8696);
    t8700 = (t8697 - t8685);
    t8701 = (t8698 - t8686);
    t8702 = (t8699 - t8687);
    t8703 = (t8700 - 0.0_f32);
    t8704 = (t8701 - 0.0_f32);
    t8705 = (t8702 - 0.0_f32);
    t8706 = (t8109 * 1.25_f32);
    t8707 = (t8110 * 1.25_f32);
    t8708 = (t8106 * 1.25_f32);
    t8709 = (t8099 * 6.0_f32);
    t8710 = (t8100 * 6.0_f32);
    t8711 = (t8101 * 6.0_f32);
    t8712 = (t8078 * 20.0_f32);
    t8713 = (t8079 * 20.0_f32);
    t8714 = (t8080 * 20.0_f32);
    t8715 = (origin[0] - t8712);
    t8716 = (t8082 - t8713);
    t8717 = (origin[2] - t8714);
    t8718 = (t8715 - t8709);
    t8719 = (t8716 - t8710);
    t8720 = (t8717 - t8711);
    t8721 = (t8718 - t8706);
    t8722 = (t8719 - t8707);
    t8723 = (t8720 - t8708);
    t8724 = (t8721 - 0.0_f32);
    t8725 = (t8722 - 0.0_f32);
    t8726 = (t8723 - 0.0_f32);
    t8727 = (t8577 * 0.0_f32);
    t8728 = (t8578 * 0.0_f32);
    t8729 = (t8727 + t8728);
    t8730 = (t8579 * 0.0_f32);
    t8731 = (t8729 + t8730);
    t8732 = !(t8731 > 9.999999747378752e-05_f32);
    if t8732 {
    } else {
    }
    t8753 = (t8599 * 0.0_f32);
    t8754 = (t8598 * 0.0_f32);
    t8755 = (t8753 + t8754);
    t8756 = (t8600 * 0.0_f32);
    t8757 = (t8755 + t8756);
    t8758 = !(t8757 > 9.999999747378752e-05_f32);
    if t8758 {
    } else {
    }
    t8779 = (t8620 * 0.0_f32);
    t8780 = (t8619 * 0.0_f32);
    t8781 = (t8779 + t8780);
    t8782 = (t8621 * 0.0_f32);
    t8783 = (t8781 + t8782);
    t8784 = !(t8783 > 9.999999747378752e-05_f32);
    if t8784 {
    } else {
    }
    t8805 = (t8641 * 0.0_f32);
    t8806 = (t8640 * 0.0_f32);
    t8807 = (t8805 + t8806);
    t8808 = (t8642 * 0.0_f32);
    t8809 = (t8807 + t8808);
    t8810 = !(t8809 > 9.999999747378752e-05_f32);
    if t8810 {
    } else {
    }
    t8831 = (t8662 * 0.0_f32);
    t8832 = (t8661 * 0.0_f32);
    t8833 = (t8832 + t8831);
    t8834 = (t8663 * 0.0_f32);
    t8835 = (t8833 + t8834);
    t8836 = !(t8835 > 9.999999747378752e-05_f32);
    if t8836 {
    } else {
    }
    t8858 = (t8683 * 0.0_f32);
    t8859 = (t8682 * 0.0_f32);
    t8860 = (t8858 + t8859);
    t8861 = (t8684 * 0.0_f32);
    t8862 = (t8860 + t8861);
    t8863 = !(t8862 > 9.999999747378752e-05_f32);
    if t8863 {
    } else {
    }
    t8884 = (t8704 * 0.0_f32);
    t8885 = (t8703 * 0.0_f32);
    t8886 = (t8884 + t8885);
    t8887 = (t8705 * 0.0_f32);
    t8888 = (t8886 + t8887);
    t8889 = !(t8888 > 9.999999747378752e-05_f32);
    if t8889 {
    } else {
    }
    t8910 = (t8725 * 0.0_f32);
    t8911 = (t8724 * 0.0_f32);
    t8912 = (t8910 + t8911);
    t8913 = (t8726 * 0.0_f32);
    t8914 = (t8912 + t8913);
    t8915 = !(t8914 > 9.999999747378752e-05_f32);
    if t8915 {
    } else {
    }
    t8938 = (t8078 * 8.0_f32);
    t8939 = (t8079 * 8.0_f32);
    t8940 = (t8080 * 8.0_f32);
    t8941 = (t8109 * 0.6000000238418579_f32);
    t8942 = (t8110 * 0.6000000238418579_f32);
    t8943 = (t8106 * 0.6000000238418579_f32);
    t8944 = (t8099 * 0.4000000059604645_f32);
    t8945 = (t8100 * 0.4000000059604645_f32);
    t8946 = (t8101 * 0.4000000059604645_f32);
    t8947 = (t8109 * 3.0999999046325684_f32);
    t8948 = (t8110 * 3.0999999046325684_f32);
    t8949 = (t8106 * 3.0999999046325684_f32);
    t8950 = (t8099 * 6.0_f32);
    t8951 = (t8100 * 6.0_f32);
    t8952 = (t8101 * 6.0_f32);
    t8953 = (t8950 + origin[0]);
    t8954 = (t8951 + t8082);
    t8955 = (t8952 + origin[2]);
    t8956 = (t8947 + t8953);
    t8957 = (t8948 + t8954);
    t8958 = (t8949 + t8955);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 144,
        points: vec![
            [t8956, t8957, t8958],
            [t8944, t8945, t8946],
            [t8941, t8942, t8943],
            [t8938, t8939, t8940],
        ],
    });
    t8959 = (t8078 * 8.0_f32);
    t8960 = (t8079 * 8.0_f32);
    t8961 = (t8080 * 8.0_f32);
    t8962 = (t8109 * 0.6000000238418579_f32);
    t8963 = (t8110 * 0.6000000238418579_f32);
    t8964 = (t8106 * 0.6000000238418579_f32);
    t8965 = (t8099 * 0.4000000059604645_f32);
    t8966 = (t8100 * 0.4000000059604645_f32);
    t8967 = (t8101 * 0.4000000059604645_f32);
    t8968 = (t8109 * 3.0999999046325684_f32);
    t8969 = (t8110 * 3.0999999046325684_f32);
    t8970 = (t8106 * 3.0999999046325684_f32);
    t8971 = (t8099 * 6.0_f32);
    t8972 = (t8100 * 6.0_f32);
    t8973 = (t8101 * 6.0_f32);
    t8974 = (origin[0] - t8971);
    t8975 = (t8082 - t8972);
    t8976 = (origin[2] - t8973);
    t8977 = (t8968 + t8974);
    t8978 = (t8969 + t8975);
    t8979 = (t8970 + t8976);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 144,
        points: vec![
            [t8977, t8978, t8979],
            [t8965, t8966, t8967],
            [t8962, t8963, t8964],
            [t8959, t8960, t8961],
        ],
    });
    t8980 = (t8109 * 1.875_f32);
    t8981 = (t8110 * 1.875_f32);
    t8982 = (t8106 * 1.875_f32);
    t8983 = (t8078 * 6.0_f32);
    t8984 = (t8079 * 6.0_f32);
    t8985 = (t8080 * 6.0_f32);
    t8986 = (t8983 - t8980);
    t8987 = (t8984 - t8981);
    t8988 = (t8985 - t8982);
    t8989 = (t8109 * 0.6000000238418579_f32);
    t8990 = (t8110 * 0.6000000238418579_f32);
    t8991 = (t8106 * 0.6000000238418579_f32);
    t8992 = (t8099 * 0.4000000059604645_f32);
    t8993 = (t8100 * 0.4000000059604645_f32);
    t8994 = (t8101 * 0.4000000059604645_f32);
    t8995 = (t8078 * 14.0_f32);
    t8996 = (t8079 * 14.0_f32);
    t8997 = (t8080 * 14.0_f32);
    t8998 = (t8109 * 1.225000023841858_f32);
    t8999 = (t8110 * 1.225000023841858_f32);
    t9000 = (t8106 * 1.225000023841858_f32);
    t9001 = (t8099 * 6.0_f32);
    t9002 = (t8100 * 6.0_f32);
    t9003 = (t8101 * 6.0_f32);
    t9004 = (t9001 + origin[0]);
    t9005 = (t9002 + t8082);
    t9006 = (t9003 + origin[2]);
    t9007 = (t8998 + t9004);
    t9008 = (t8999 + t9005);
    t9009 = (t9000 + t9006);
    t9010 = (t8995 + t9007);
    t9011 = (t8996 + t9008);
    t9012 = (t8997 + t9009);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 144,
        points: vec![
            [t9010, t9011, t9012],
            [t8992, t8993, t8994],
            [t8989, t8990, t8991],
            [t8986, t8987, t8988],
        ],
    });
    t9013 = (t8109 * 1.875_f32);
    t9014 = (t8110 * 1.875_f32);
    t9015 = (t8106 * 1.875_f32);
    t9016 = (t8078 * 6.0_f32);
    t9017 = (t8079 * 6.0_f32);
    t9018 = (t8080 * 6.0_f32);
    t9019 = (t9016 - t9013);
    t9020 = (t9017 - t9014);
    t9021 = (t9018 - t9015);
    t9022 = (t8109 * 0.6000000238418579_f32);
    t9023 = (t8110 * 0.6000000238418579_f32);
    t9024 = (t8106 * 0.6000000238418579_f32);
    t9025 = (t8099 * 0.4000000059604645_f32);
    t9026 = (t8100 * 0.4000000059604645_f32);
    t9027 = (t8101 * 0.4000000059604645_f32);
    t9028 = (t8078 * 14.0_f32);
    t9029 = (t8079 * 14.0_f32);
    t9030 = (t8080 * 14.0_f32);
    t9031 = (t8109 * 1.225000023841858_f32);
    t9032 = (t8110 * 1.225000023841858_f32);
    t9033 = (t8106 * 1.225000023841858_f32);
    t9034 = (t8099 * 6.0_f32);
    t9035 = (t8100 * 6.0_f32);
    t9036 = (t8101 * 6.0_f32);
    t9037 = (origin[0] - t9034);
    t9038 = (t8082 - t9035);
    t9039 = (origin[2] - t9036);
    t9040 = (t9031 + t9037);
    t9041 = (t9032 + t9038);
    t9042 = (t9033 + t9039);
    t9043 = (t9028 + t9040);
    t9044 = (t9029 + t9041);
    t9045 = (t9030 + t9042);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 144,
        points: vec![
            [t9043, t9044, t9045],
            [t9025, t9026, t9027],
            [t9022, t9023, t9024],
            [t9019, t9020, t9021],
        ],
    });
    t9046 = (t8109 * 1.875_f32);
    t9047 = (t8110 * 1.875_f32);
    t9048 = (t8106 * 1.875_f32);
    t9049 = (t8078 * 6.0_f32);
    t9050 = (t8079 * 6.0_f32);
    t9051 = (t8080 * 6.0_f32);
    t9052 = (t9046 + t9049);
    t9053 = (t9047 + t9050);
    t9054 = (t9048 + t9051);
    t9055 = (t8109 * 0.6000000238418579_f32);
    t9056 = (t8110 * 0.6000000238418579_f32);
    t9057 = (t8106 * 0.6000000238418579_f32);
    t9058 = (t8099 * 0.4000000059604645_f32);
    t9059 = (t8100 * 0.4000000059604645_f32);
    t9060 = (t8101 * 0.4000000059604645_f32);
    t9061 = (t8078 * 14.0_f32);
    t9062 = (t8079 * 14.0_f32);
    t9063 = (t8080 * 14.0_f32);
    t9064 = (t8109 * 1.225000023841858_f32);
    t9065 = (t8110 * 1.225000023841858_f32);
    t9066 = (t8106 * 1.225000023841858_f32);
    t9067 = (t8099 * 6.0_f32);
    t9068 = (t8100 * 6.0_f32);
    t9069 = (t8101 * 6.0_f32);
    t9070 = (t9067 + origin[0]);
    t9071 = (t9068 + t8082);
    t9072 = (t9069 + origin[2]);
    t9073 = (t9064 + t9070);
    t9074 = (t9065 + t9071);
    t9075 = (t9066 + t9072);
    t9076 = (t9073 - t9061);
    t9077 = (t9074 - t9062);
    t9078 = (t9075 - t9063);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 144,
        points: vec![
            [t9076, t9077, t9078],
            [t9058, t9059, t9060],
            [t9055, t9056, t9057],
            [t9052, t9053, t9054],
        ],
    });
    t9079 = (t8109 * 1.875_f32);
    t9080 = (t8110 * 1.875_f32);
    t9081 = (t8106 * 1.875_f32);
    t9082 = (t8078 * 6.0_f32);
    t9083 = (t8079 * 6.0_f32);
    t9084 = (t8080 * 6.0_f32);
    t9085 = (t9079 + t9082);
    t9086 = (t9080 + t9083);
    t9087 = (t9081 + t9084);
    t9088 = (t8109 * 0.6000000238418579_f32);
    t9089 = (t8110 * 0.6000000238418579_f32);
    t9090 = (t8106 * 0.6000000238418579_f32);
    t9091 = (t8099 * 0.4000000059604645_f32);
    t9092 = (t8100 * 0.4000000059604645_f32);
    t9093 = (t8101 * 0.4000000059604645_f32);
    t9094 = (t8078 * 14.0_f32);
    t9095 = (t8079 * 14.0_f32);
    t9096 = (t8080 * 14.0_f32);
    t9097 = (t8109 * 1.225000023841858_f32);
    t9098 = (t8110 * 1.225000023841858_f32);
    t9099 = (t8106 * 1.225000023841858_f32);
    t9100 = (t8099 * 6.0_f32);
    t9101 = (t8100 * 6.0_f32);
    t9102 = (t8101 * 6.0_f32);
    t9103 = (origin[0] - t9100);
    t9104 = (t8082 - t9101);
    t9105 = (origin[2] - t9102);
    t9106 = (t9097 + t9103);
    t9107 = (t9098 + t9104);
    t9108 = (t9099 + t9105);
    t9109 = (t9106 - t9094);
    t9110 = (t9107 - t9095);
    t9111 = (t9108 - t9096);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 144,
        points: vec![
            [t9109, t9110, t9111],
            [t9091, t9092, t9093],
            [t9088, t9089, t9090],
            [t9085, t9086, t9087],
        ],
    });
    t9112 = (t8578 + 0.0_f32);
    t9113 = (t9112 / t8110);
    t9114 = (t9113 * 0.5_f32);
    t9115 = (t8078 * 0.4000000059604645_f32);
    t9116 = (t8079 * 0.4000000059604645_f32);
    t9117 = (t8080 * 0.4000000059604645_f32);
    t9118 = (t8109 * t9114);
    t9119 = (t8110 * t9114);
    t9120 = (t8106 * t9114);
    t9121 = (t8099 * 0.4000000059604645_f32);
    t9122 = (t8100 * 0.4000000059604645_f32);
    t9123 = (t8101 * 0.4000000059604645_f32);
    t9124 = (t8109 * t9114);
    t9125 = (t8110 * t9114);
    t9126 = (t8106 * t9114);
    t9127 = (0.0_f32 + t8577);
    t9128 = (0.0_f32 + t8578);
    t9129 = (0.0_f32 + t8579);
    t9130 = (t9127 - t9124);
    t9131 = (t9128 - t9125);
    t9132 = (t9129 - t9126);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 144,
        points: vec![
            [t9130, t9131, t9132],
            [t9121, t9122, t9123],
            [t9118, t9119, t9120],
            [t9115, t9116, t9117],
        ],
    });
    t9133 = (t8599 + 0.0_f32);
    t9134 = (t9133 / t8110);
    t9135 = (t9134 * 0.5_f32);
    t9136 = (t8078 * 0.4000000059604645_f32);
    t9137 = (t8079 * 0.4000000059604645_f32);
    t9138 = (t8080 * 0.4000000059604645_f32);
    t9139 = (t8109 * t9135);
    t9140 = (t8110 * t9135);
    t9141 = (t8106 * t9135);
    t9142 = (t8099 * 0.4000000059604645_f32);
    t9143 = (t8100 * 0.4000000059604645_f32);
    t9144 = (t8101 * 0.4000000059604645_f32);
    t9145 = (t8109 * t9135);
    t9146 = (t8110 * t9135);
    t9147 = (t8106 * t9135);
    t9148 = (0.0_f32 + t8598);
    t9149 = (0.0_f32 + t8599);
    t9150 = (0.0_f32 + t8600);
    t9151 = (t9148 - t9145);
    t9152 = (t9149 - t9146);
    t9153 = (t9150 - t9147);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 144,
        points: vec![
            [t9151, t9152, t9153],
            [t9142, t9143, t9144],
            [t9139, t9140, t9141],
            [t9136, t9137, t9138],
        ],
    });
    t9154 = (t8620 + 0.0_f32);
    t9155 = (t9154 / t8110);
    t9156 = (t9155 * 0.5_f32);
    t9157 = (t8078 * 0.4000000059604645_f32);
    t9158 = (t8079 * 0.4000000059604645_f32);
    t9159 = (t8080 * 0.4000000059604645_f32);
    t9160 = (t8109 * t9156);
    t9161 = (t8110 * t9156);
    t9162 = (t8106 * t9156);
    t9163 = (t8099 * 0.4000000059604645_f32);
    t9164 = (t8100 * 0.4000000059604645_f32);
    t9165 = (t8101 * 0.4000000059604645_f32);
    t9166 = (t8109 * t9156);
    t9167 = (t8110 * t9156);
    t9168 = (t8106 * t9156);
    t9169 = (0.0_f32 + t8619);
    t9170 = (0.0_f32 + t8620);
    t9171 = (0.0_f32 + t8621);
    t9172 = (t9169 - t9166);
    t9173 = (t9170 - t9167);
    t9174 = (t9171 - t9168);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 144,
        points: vec![
            [t9172, t9173, t9174],
            [t9163, t9164, t9165],
            [t9160, t9161, t9162],
            [t9157, t9158, t9159],
        ],
    });
    t9175 = (t8641 + 0.0_f32);
    t9176 = (t9175 / t8110);
    t9177 = (t9176 * 0.5_f32);
    t9178 = (t8078 * 0.4000000059604645_f32);
    t9179 = (t8079 * 0.4000000059604645_f32);
    t9180 = (t8080 * 0.4000000059604645_f32);
    t9181 = (t8109 * t9177);
    t9182 = (t8110 * t9177);
    t9183 = (t8106 * t9177);
    t9184 = (t8099 * 0.4000000059604645_f32);
    t9185 = (t8100 * 0.4000000059604645_f32);
    t9186 = (t8101 * 0.4000000059604645_f32);
    t9187 = (t8109 * t9177);
    t9188 = (t8110 * t9177);
    t9189 = (t8106 * t9177);
    t9190 = (0.0_f32 + t8640);
    t9191 = (0.0_f32 + t8641);
    t9192 = (0.0_f32 + t8642);
    t9193 = (t9190 - t9187);
    t9194 = (t9191 - t9188);
    t9195 = (t9192 - t9189);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 144,
        points: vec![
            [t9193, t9194, t9195],
            [t9184, t9185, t9186],
            [t9181, t9182, t9183],
            [t9178, t9179, t9180],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 1,
        points: vec![
            [t8619, t8620, t8621],
            [t8577, t8578, t8579],
            [t8598, t8599, t8600],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 1,
        points: vec![
            [t8598, t8599, t8600],
            [t8640, t8641, t8642],
            [t8619, t8620, t8621],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 1,
        points: vec![
            [t8577, t8578, t8579],
            [t8661, t8662, t8663],
            [t8682, t8683, t8684],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 1,
        points: vec![
            [t8682, t8683, t8684],
            [t8598, t8599, t8600],
            [t8577, t8578, t8579],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 1,
        points: vec![
            [t8703, t8704, t8705],
            [t8619, t8620, t8621],
            [t8640, t8641, t8642],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 1,
        points: vec![
            [t8640, t8641, t8642],
            [t8724, t8725, t8726],
            [t8703, t8704, t8705],
        ],
    });
}

pub fn kind_18(
    kind: u8,
    terrain: &Terrain,
    origin: V3,
    axis: V3,
    water: f32,
    rng: &mut RandomState,
    out: &mut Vec<Primitive>,
) {
    let mut t9196: f32 = 0.0;
    let mut t9198: f32 = 0.0;
    let mut t9199: f32 = 0.0;
    let mut t9201: f32 = 0.0;
    let mut t9202: f32 = 0.0;
    let mut t9204: f32 = 0.0;
    let mut t9205: f32 = 0.0;
    let mut t9207: f32 = 0.0;
    let mut t9208: f32 = 0.0;
    let mut t9209: f32 = 0.0;
    let mut t9210: f32 = 0.0;
    let mut t9211: f32 = 0.0;
    let mut t9212: f32 = 0.0;
    let mut t9213: f32 = 0.0;
    let mut t9214: f32 = 0.0;
    let mut t9215: f32 = 0.0;
    let mut t9216: f32 = 0.0;
    let mut t9217: f32 = 0.0;
    let mut t9218: f32 = 0.0;
    let mut t9219: f32 = 0.0;
    let mut t9220: f32 = 0.0;
    let mut t9221: f32 = 0.0;
    let mut t9222: f32 = 0.0;
    let mut t9223: f32 = 0.0;
    let mut t9224: f32 = 0.0;
    let mut t9225: f32 = 0.0;
    let mut t9226: f32 = 0.0;
    let mut t9227: f32 = 0.0;
    let mut t9228: f32 = 0.0;
    let mut t9229: f32 = 0.0;
    let mut t9230: f32 = 0.0;
    let mut t9231: f32 = 0.0;
    let mut t9232: f32 = 0.0;
    let mut t9233: f32 = 0.0;
    let mut t9234: f32 = 0.0;
    let mut t9235: f32 = 0.0;
    let mut t9236: f32 = 0.0;
    let mut t9237: f32 = 0.0;
    let mut t9238: f32 = 0.0;
    let mut t9239: f32 = 0.0;
    let mut t9240: f32 = 0.0;
    let mut t9241: f32 = 0.0;
    let mut t9242: f32 = 0.0;
    let mut t9243: f32 = 0.0;
    let mut t9244: f32 = 0.0;
    let mut t9245: f32 = 0.0;
    let mut t9246: f32 = 0.0;
    let mut t9247: f32 = 0.0;
    let mut t9248: f32 = 0.0;
    let mut t9249: f32 = 0.0;
    let mut t9250: f32 = 0.0;
    let mut t9251: f32 = 0.0;
    let mut t9252: f32 = 0.0;
    let mut t9253: f32 = 0.0;
    let mut t9255: f32 = 0.0;
    let mut t9256: f32 = 0.0;
    let mut t9258: f32 = 0.0;
    let mut t9259: f32 = 0.0;
    let mut t9261: f32 = 0.0;
    let mut t9262: f32 = 0.0;
    let mut t9264: f32 = 0.0;
    let mut t9265: f32 = 0.0;
    let mut t9267: f32 = 0.0;
    let mut t9268: f32 = 0.0;
    let mut t9270: f32 = 0.0;
    let mut t9271: f32 = 0.0;
    let mut t9273: f32 = 0.0;
    let mut t9274: f32 = 0.0;
    let mut t9276: f32 = 0.0;
    let mut t9277: f32 = 0.0;
    let mut t9279: f32 = 0.0;
    let mut t9280: f32 = 0.0;
    let mut t9282: f32 = 0.0;
    let mut t9283: f32 = 0.0;
    let mut t9285: f32 = 0.0;
    let mut t9286: f32 = 0.0;
    let mut t9288: f32 = 0.0;
    let mut t9289: f32 = 0.0;
    let mut t9291: f32 = 0.0;
    let mut t9292: f32 = 0.0;
    let mut t9294: f32 = 0.0;
    let mut t9295: f32 = 0.0;
    let mut t9297: f32 = 0.0;
    let mut t9298: f32 = 0.0;
    let mut t9300: f32 = 0.0;
    let mut t9301: f32 = 0.0;
    let mut t9303: f32 = 0.0;
    let mut t9304: f32 = 0.0;
    let mut t9306: f32 = 0.0;
    let mut t9307: f32 = 0.0;
    let mut t9309: f32 = 0.0;
    let mut t9310: f32 = 0.0;
    let mut t9312: f32 = 0.0;
    let mut t9313: f32 = 0.0;
    let mut t9315: f32 = 0.0;
    let mut t9316: f32 = 0.0;
    let mut t9318: f32 = 0.0;
    let mut t9319: f32 = 0.0;
    let mut t9321: f32 = 0.0;
    let mut t9322: f32 = 0.0;
    let mut t9324: f32 = 0.0;
    let mut t9325: f32 = 0.0;
    let mut t9327: f32 = 0.0;
    let mut t9328: f32 = 0.0;
    let mut t9330: f32 = 0.0;
    let mut t9331: f32 = 0.0;
    let mut t9333: f32 = 0.0;
    let mut t9334: f32 = 0.0;
    let mut t9336: f32 = 0.0;
    let mut t9337: f32 = 0.0;
    let mut t9339: f32 = 0.0;
    let mut t9340: f32 = 0.0;
    let mut t9342: f32 = 0.0;
    let mut t9343: f32 = 0.0;
    let mut t9345: f32 = 0.0;
    let mut t9346: f32 = 0.0;
    let mut t9348: f32 = 0.0;
    let mut t9349: f32 = 0.0;
    let mut t9351: f32 = 0.0;
    let mut t9352: f32 = 0.0;
    let mut t9354: f32 = 0.0;
    let mut t9355: f32 = 0.0;
    let mut t9357: f32 = 0.0;
    let mut t9358: f32 = 0.0;
    let mut t9360: f32 = 0.0;
    let mut t9361: f32 = 0.0;
    let mut t9362: f32 = 0.0;
    let mut t9363: f32 = 0.0;
    let mut t9364: f32 = 0.0;
    let mut t9365: f32 = 0.0;
    let mut t9366: f32 = 0.0;
    let mut t9367: f32 = 0.0;
    let mut t9368: f32 = 0.0;
    let mut t9369: f32 = 0.0;
    let mut t9370: bool = false;
    let mut t9395: f32 = 0.0;
    let mut t9396: f32 = 0.0;
    let mut t9397: f32 = 0.0;
    let mut t9398: f32 = 0.0;
    let mut t9399: f32 = 0.0;
    let mut t9400: f32 = 0.0;
    let mut t9401: f32 = 0.0;
    let mut t9402: f32 = 0.0;
    let mut t9403: f32 = 0.0;
    let mut t9404: bool = false;
    let mut t9429: f32 = 0.0;
    let mut t9430: f32 = 0.0;
    let mut t9431: f32 = 0.0;
    let mut t9432: f32 = 0.0;
    let mut t9433: f32 = 0.0;
    let mut t9434: f32 = 0.0;
    let mut t9435: f32 = 0.0;
    let mut t9436: f32 = 0.0;
    let mut t9437: f32 = 0.0;
    let mut t9438: bool = false;
    let mut t9463: f32 = 0.0;
    let mut t9464: f32 = 0.0;
    let mut t9465: f32 = 0.0;
    let mut t9466: f32 = 0.0;
    let mut t9467: f32 = 0.0;
    let mut t9468: f32 = 0.0;
    let mut t9469: f32 = 0.0;
    let mut t9470: f32 = 0.0;
    let mut t9471: f32 = 0.0;
    let mut t9472: bool = false;
    let mut t9497: f32 = 0.0;
    let mut t9498: f32 = 0.0;
    let mut t9499: f32 = 0.0;
    let mut t9500: f32 = 0.0;
    let mut t9501: f32 = 0.0;
    let mut t9502: f32 = 0.0;
    let mut t9503: f32 = 0.0;
    let mut t9504: f32 = 0.0;
    let mut t9505: f32 = 0.0;
    let mut t9506: bool = false;
    let mut t9531: f32 = 0.0;
    let mut t9532: f32 = 0.0;
    let mut t9533: f32 = 0.0;
    let mut t9534: f32 = 0.0;
    let mut t9535: f32 = 0.0;
    let mut t9536: f32 = 0.0;
    let mut t9537: f32 = 0.0;
    let mut t9538: f32 = 0.0;
    let mut t9539: f32 = 0.0;
    let mut t9540: bool = false;
    let mut t9565: f32 = 0.0;
    let mut t9566: f32 = 0.0;
    let mut t9567: f32 = 0.0;
    let mut t9568: f32 = 0.0;
    let mut t9569: f32 = 0.0;
    let mut t9570: f32 = 0.0;
    let mut t9571: f32 = 0.0;
    let mut t9572: f32 = 0.0;
    let mut t9573: f32 = 0.0;
    let mut t9574: bool = false;
    let mut t9599: f32 = 0.0;
    let mut t9600: f32 = 0.0;
    let mut t9601: f32 = 0.0;
    let mut t9602: f32 = 0.0;
    let mut t9603: f32 = 0.0;
    let mut t9604: f32 = 0.0;
    let mut t9605: f32 = 0.0;
    let mut t9606: f32 = 0.0;
    let mut t9607: f32 = 0.0;
    let mut t9608: bool = false;
    let mut t9633: f32 = 0.0;
    let mut t9634: f32 = 0.0;
    let mut t9635: f32 = 0.0;
    let mut t9636: f32 = 0.0;
    let mut t9637: f32 = 0.0;
    let mut t9638: f32 = 0.0;
    let mut t9639: f32 = 0.0;
    let mut t9640: f32 = 0.0;
    let mut t9641: f32 = 0.0;
    let mut t9642: bool = false;
    let mut t9667: f32 = 0.0;
    let mut t9668: f32 = 0.0;
    let mut t9669: f32 = 0.0;
    let mut t9670: f32 = 0.0;
    let mut t9671: f32 = 0.0;
    let mut t9672: f32 = 0.0;
    let mut t9673: f32 = 0.0;
    let mut t9674: f32 = 0.0;
    let mut t9675: f32 = 0.0;
    let mut t9676: bool = false;
    let mut t9701: f32 = 0.0;
    let mut t9702: f32 = 0.0;
    let mut t9703: f32 = 0.0;
    let mut t9704: f32 = 0.0;
    let mut t9705: f32 = 0.0;
    let mut t9706: f32 = 0.0;
    let mut t9707: f32 = 0.0;
    let mut t9708: f32 = 0.0;
    let mut t9709: f32 = 0.0;
    let mut t9710: f32 = 0.0;
    let mut t9711: f32 = 0.0;
    let mut t9712: f32 = 0.0;
    let mut t9713: f32 = 0.0;
    let mut t9714: f32 = 0.0;
    let mut t9715: f32 = 0.0;
    let mut t9716: f32 = 0.0;
    let mut t9717: f32 = 0.0;
    let mut t9718: f32 = 0.0;
    let mut t9719: f32 = 0.0;
    let mut t9720: f32 = 0.0;
    let mut t9721: f32 = 0.0;
    let mut t9722: f32 = 0.0;
    let mut t9723: f32 = 0.0;
    let mut t9724: f32 = 0.0;
    let mut t9725: f32 = 0.0;
    let mut t9726: f32 = 0.0;
    let mut t9727: f32 = 0.0;
    let mut t9728: f32 = 0.0;
    let mut t9729: f32 = 0.0;
    let mut t9730: f32 = 0.0;
    let mut t9731: f32 = 0.0;
    let mut t9732: f32 = 0.0;
    let mut t9733: f32 = 0.0;
    let mut t9734: f32 = 0.0;
    let mut t9735: f32 = 0.0;
    let mut t9736: f32 = 0.0;
    let mut t9737: f32 = 0.0;
    let mut t9738: f32 = 0.0;
    let mut t9739: f32 = 0.0;
    let mut t9740: f32 = 0.0;
    let mut t9741: f32 = 0.0;
    let mut t9742: f32 = 0.0;
    let mut t9743: f32 = 0.0;
    let mut t9744: f32 = 0.0;
    let mut t9745: f32 = 0.0;
    let mut t9746: f32 = 0.0;
    let mut t9747: f32 = 0.0;
    let mut t9748: f32 = 0.0;
    let mut t9749: f32 = 0.0;
    let mut t9750: f32 = 0.0;
    let mut t9751: f32 = 0.0;
    let mut t9752: f32 = 0.0;
    let mut t9753: f32 = 0.0;
    let mut t9754: f32 = 0.0;
    let mut t9755: f32 = 0.0;
    let mut t9756: f32 = 0.0;
    let mut t9757: f32 = 0.0;
    let mut t9758: f32 = 0.0;
    let mut t9759: f32 = 0.0;
    let mut t9760: f32 = 0.0;
    let mut t9761: f32 = 0.0;
    let mut t9762: f32 = 0.0;
    let mut t9763: f32 = 0.0;
    let mut t9764: f32 = 0.0;
    let mut t9765: f32 = 0.0;
    let mut t9766: bool = false;
    let mut t9787: f32 = 0.0;
    let mut t9788: f32 = 0.0;
    let mut t9789: f32 = 0.0;
    let mut t9790: f32 = 0.0;
    let mut t9791: f32 = 0.0;
    let mut t9792: bool = false;
    let mut t9813: f32 = 0.0;
    let mut t9814: f32 = 0.0;
    let mut t9815: f32 = 0.0;
    let mut t9816: f32 = 0.0;
    let mut t9817: f32 = 0.0;
    let mut t9818: bool = false;
    let mut t9839: f32 = 0.0;
    let mut t9840: f32 = 0.0;
    let mut t9841: f32 = 0.0;
    let mut t9842: f32 = 0.0;
    let mut t9843: f32 = 0.0;
    let mut t9844: bool = false;
    let mut t9865: f32 = 0.0;
    let mut t9866: f32 = 0.0;
    let mut t9867: f32 = 0.0;
    let mut t9868: f32 = 0.0;
    let mut t9869: f32 = 0.0;
    let mut t9870: bool = false;
    let mut t9892: f32 = 0.0;
    let mut t9893: f32 = 0.0;
    let mut t9894: f32 = 0.0;
    let mut t9895: f32 = 0.0;
    let mut t9896: f32 = 0.0;
    let mut t9897: bool = false;
    let mut t9918: f32 = 0.0;
    let mut t9919: f32 = 0.0;
    let mut t9920: f32 = 0.0;
    let mut t9921: f32 = 0.0;
    let mut t9922: f32 = 0.0;
    let mut t9923: bool = false;
    let mut t9944: f32 = 0.0;
    let mut t9945: f32 = 0.0;
    let mut t9946: f32 = 0.0;
    let mut t9947: f32 = 0.0;
    let mut t9948: f32 = 0.0;
    let mut t9949: bool = false;
    let mut t9972: f32 = 0.0;
    let mut t9973: f32 = 0.0;
    let mut t9974: f32 = 0.0;
    let mut t9975: f32 = 0.0;
    let mut t9976: f32 = 0.0;
    let mut t9977: f32 = 0.0;
    let mut t9978: f32 = 0.0;
    let mut t9979: f32 = 0.0;
    let mut t9980: f32 = 0.0;
    let mut t9981: f32 = 0.0;
    let mut t9982: f32 = 0.0;
    let mut t9983: f32 = 0.0;
    let mut t9984: f32 = 0.0;
    let mut t9985: f32 = 0.0;
    let mut t9986: f32 = 0.0;
    let mut t9987: f32 = 0.0;
    let mut t9988: f32 = 0.0;
    let mut t9989: f32 = 0.0;
    let mut t9990: f32 = 0.0;
    let mut t9991: f32 = 0.0;
    let mut t9992: f32 = 0.0;
    let mut t9993: f32 = 0.0;
    let mut t9994: f32 = 0.0;
    let mut t9995: f32 = 0.0;
    let mut t9996: f32 = 0.0;
    let mut t9997: f32 = 0.0;
    let mut t9998: f32 = 0.0;
    let mut t9999: f32 = 0.0;
    let mut t10000: f32 = 0.0;
    let mut t10001: f32 = 0.0;
    let mut t10002: f32 = 0.0;
    let mut t10003: f32 = 0.0;
    let mut t10004: f32 = 0.0;
    let mut t10005: f32 = 0.0;
    let mut t10006: f32 = 0.0;
    let mut t10007: f32 = 0.0;
    let mut t10008: f32 = 0.0;
    let mut t10009: f32 = 0.0;
    let mut t10010: f32 = 0.0;
    let mut t10011: f32 = 0.0;
    let mut t10012: f32 = 0.0;
    let mut t10013: f32 = 0.0;
    let mut t10014: f32 = 0.0;
    let mut t10015: f32 = 0.0;
    let mut t10016: f32 = 0.0;
    let mut t10017: f32 = 0.0;
    let mut t10018: f32 = 0.0;
    let mut t10019: f32 = 0.0;
    let mut t10020: f32 = 0.0;
    let mut t10021: f32 = 0.0;
    let mut t10022: f32 = 0.0;
    let mut t10023: f32 = 0.0;
    let mut t10024: f32 = 0.0;
    let mut t10025: f32 = 0.0;
    let mut t10026: f32 = 0.0;
    let mut t10027: f32 = 0.0;
    let mut t10028: f32 = 0.0;
    let mut t10029: f32 = 0.0;
    let mut t10030: f32 = 0.0;
    let mut t10031: f32 = 0.0;
    let mut t10032: f32 = 0.0;
    let mut t10033: f32 = 0.0;
    let mut t10034: f32 = 0.0;
    let mut t10035: f32 = 0.0;
    let mut t10036: f32 = 0.0;
    let mut t10037: f32 = 0.0;
    let mut t10038: f32 = 0.0;
    let mut t10039: f32 = 0.0;
    let mut t10040: f32 = 0.0;
    let mut t10041: f32 = 0.0;
    let mut t10042: f32 = 0.0;
    let mut t10043: f32 = 0.0;
    let mut t10044: f32 = 0.0;
    let mut t10045: f32 = 0.0;
    let mut t10046: f32 = 0.0;
    let mut t10047: f32 = 0.0;
    let mut t10048: f32 = 0.0;
    let mut t10049: f32 = 0.0;
    let mut t10050: f32 = 0.0;
    let mut t10051: f32 = 0.0;
    let mut t10052: f32 = 0.0;
    let mut t10053: f32 = 0.0;
    let mut t10054: f32 = 0.0;
    let mut t10055: f32 = 0.0;
    let mut t10056: f32 = 0.0;
    let mut t10057: f32 = 0.0;
    let mut t10058: f32 = 0.0;
    let mut t10059: f32 = 0.0;
    let mut t10060: f32 = 0.0;
    let mut t10061: f32 = 0.0;
    let mut t10062: f32 = 0.0;
    let mut t10063: f32 = 0.0;
    let mut t10064: f32 = 0.0;
    let mut t10065: f32 = 0.0;
    let mut t10066: f32 = 0.0;
    let mut t10067: f32 = 0.0;
    let mut t10068: f32 = 0.0;
    let mut t10069: f32 = 0.0;
    let mut t10070: f32 = 0.0;
    let mut t10071: f32 = 0.0;
    let mut t10072: f32 = 0.0;
    let mut t10073: f32 = 0.0;
    let mut t10074: f32 = 0.0;
    let mut t10075: f32 = 0.0;
    let mut t10076: f32 = 0.0;
    let mut t10077: f32 = 0.0;
    let mut t10078: f32 = 0.0;
    let mut t10079: f32 = 0.0;
    let mut t10080: f32 = 0.0;
    let mut t10081: f32 = 0.0;
    let mut t10082: f32 = 0.0;
    let mut t10083: f32 = 0.0;
    let mut t10084: f32 = 0.0;
    let mut t10085: f32 = 0.0;
    let mut t10086: f32 = 0.0;
    let mut t10087: f32 = 0.0;
    let mut t10088: f32 = 0.0;
    let mut t10089: f32 = 0.0;
    let mut t10090: f32 = 0.0;
    let mut t10091: f32 = 0.0;
    let mut t10092: f32 = 0.0;
    let mut t10093: f32 = 0.0;
    let mut t10094: f32 = 0.0;
    let mut t10095: f32 = 0.0;
    let mut t10096: f32 = 0.0;
    let mut t10097: f32 = 0.0;
    let mut t10098: f32 = 0.0;
    let mut t10099: f32 = 0.0;
    let mut t10100: f32 = 0.0;
    let mut t10101: f32 = 0.0;
    let mut t10102: f32 = 0.0;
    let mut t10103: f32 = 0.0;
    let mut t10104: f32 = 0.0;
    let mut t10105: f32 = 0.0;
    let mut t10106: f32 = 0.0;
    let mut t10107: f32 = 0.0;
    let mut t10108: f32 = 0.0;
    let mut t10109: f32 = 0.0;
    let mut t10110: f32 = 0.0;
    let mut t10111: f32 = 0.0;
    let mut t10112: f32 = 0.0;
    let mut t10113: f32 = 0.0;
    let mut t10114: f32 = 0.0;
    let mut t10115: f32 = 0.0;
    let mut t10116: f32 = 0.0;
    let mut t10117: f32 = 0.0;
    let mut t10118: f32 = 0.0;
    let mut t10119: f32 = 0.0;
    let mut t10120: f32 = 0.0;
    let mut t10121: f32 = 0.0;
    let mut t10122: f32 = 0.0;
    let mut t10123: f32 = 0.0;
    let mut t10124: f32 = 0.0;
    let mut t10125: f32 = 0.0;
    let mut t10126: f32 = 0.0;
    let mut t10127: f32 = 0.0;
    let mut t10128: f32 = 0.0;
    let mut t10129: f32 = 0.0;
    let mut t10130: f32 = 0.0;
    let mut t10131: f32 = 0.0;
    let mut t10132: f32 = 0.0;
    let mut t10133: f32 = 0.0;
    let mut t10134: f32 = 0.0;
    let mut t10135: f32 = 0.0;
    let mut t10136: f32 = 0.0;
    let mut t10137: f32 = 0.0;
    let mut t10138: f32 = 0.0;
    let mut t10139: f32 = 0.0;
    let mut t10140: f32 = 0.0;
    let mut t10141: f32 = 0.0;
    let mut t10142: f32 = 0.0;
    let mut t10143: f32 = 0.0;
    let mut t10144: f32 = 0.0;
    let mut t10145: f32 = 0.0;
    let mut t10146: f32 = 0.0;
    let mut t10147: f32 = 0.0;
    let mut t10148: f32 = 0.0;
    let mut t10149: f32 = 0.0;
    let mut t10150: f32 = 0.0;
    let mut t10151: f32 = 0.0;
    let mut t10152: f32 = 0.0;
    let mut t10153: f32 = 0.0;
    let mut t10154: f32 = 0.0;
    let mut t10155: f32 = 0.0;
    let mut t10156: f32 = 0.0;
    let mut t10157: f32 = 0.0;
    let mut t10158: f32 = 0.0;
    let mut t10159: f32 = 0.0;
    let mut t10160: f32 = 0.0;
    let mut t10161: f32 = 0.0;
    let mut t10162: f32 = 0.0;
    let mut t10163: f32 = 0.0;
    let mut t10164: f32 = 0.0;
    let mut t10165: f32 = 0.0;
    let mut t10166: f32 = 0.0;
    let mut t10167: f32 = 0.0;
    let mut t10168: f32 = 0.0;
    let mut t10169: f32 = 0.0;
    let mut t10170: f32 = 0.0;
    let mut t10171: f32 = 0.0;
    let mut t10172: f32 = 0.0;
    let mut t10173: f32 = 0.0;
    let mut t10174: f32 = 0.0;
    let mut t10175: f32 = 0.0;
    let mut t10176: f32 = 0.0;
    let mut t10177: f32 = 0.0;
    let mut t10178: f32 = 0.0;
    let mut t10179: f32 = 0.0;
    let mut t10180: f32 = 0.0;
    let mut t10181: f32 = 0.0;
    let mut t10182: f32 = 0.0;
    let mut t10183: f32 = 0.0;
    let mut t10184: f32 = 0.0;
    let mut t10185: f32 = 0.0;
    let mut t10186: f32 = 0.0;
    let mut t10187: f32 = 0.0;
    let mut t10188: f32 = 0.0;
    let mut t10189: f32 = 0.0;
    let mut t10190: f32 = 0.0;
    let mut t10191: f32 = 0.0;
    let mut t10192: f32 = 0.0;
    let mut t10193: f32 = 0.0;
    let mut t10194: f32 = 0.0;
    let mut t10195: f32 = 0.0;
    let mut t10196: f32 = 0.0;
    let mut t10197: f32 = 0.0;
    let mut t10198: f32 = 0.0;
    let mut t10199: f32 = 0.0;
    let mut t10200: f32 = 0.0;
    let mut t10201: f32 = 0.0;
    let mut t10202: f32 = 0.0;
    let mut t10203: f32 = 0.0;
    let mut t10204: f32 = 0.0;
    let mut t10205: f32 = 0.0;
    let mut t10206: f32 = 0.0;
    let mut t10207: f32 = 0.0;
    let mut t10208: f32 = 0.0;
    let mut t10209: f32 = 0.0;
    let mut t10210: f32 = 0.0;
    let mut t10211: f32 = 0.0;
    let mut t10212: f32 = 0.0;
    let mut t10213: f32 = 0.0;
    let mut t10214: f32 = 0.0;
    let mut t10215: f32 = 0.0;
    let mut t10216: f32 = 0.0;
    let mut t10217: f32 = 0.0;
    let mut t10218: f32 = 0.0;
    let mut t10219: f32 = 0.0;
    let mut t10220: f32 = 0.0;
    let mut t10221: f32 = 0.0;
    let mut t10222: f32 = 0.0;
    let mut t10223: f32 = 0.0;
    let mut t10224: f32 = 0.0;
    let mut t10225: f32 = 0.0;
    let mut t10226: f32 = 0.0;
    let mut t10227: f32 = 0.0;
    let mut t10228: f32 = 0.0;
    let mut t10229: f32 = 0.0;
    let mut t10230: f32 = 0.0;
    let mut t10231: f32 = 0.0;
    let mut t10232: f32 = 0.0;
    let mut t10233: f32 = 0.0;
    let mut t10234: f32 = 0.0;
    let mut t10235: f32 = 0.0;
    let mut t10236: f32 = 0.0;
    let mut t10237: f32 = 0.0;
    let mut t10238: f32 = 0.0;
    let mut t10239: f32 = 0.0;
    let mut t10240: f32 = 0.0;
    let mut t10241: f32 = 0.0;
    let mut t10242: f32 = 0.0;
    let mut t10243: f32 = 0.0;
    let mut t10244: f32 = 0.0;
    let mut t10245: f32 = 0.0;
    let mut t10246: f32 = 0.0;
    let mut t10247: f32 = 0.0;
    let mut t10248: f32 = 0.0;
    let mut t10249: f32 = 0.0;
    let mut t10250: f32 = 0.0;
    let mut t10251: f32 = 0.0;
    let mut t10252: f32 = 0.0;
    let mut t10253: f32 = 0.0;
    let mut t10254: f32 = 0.0;
    let mut t10255: f32 = 0.0;
    let mut t10256: f32 = 0.0;
    let mut t10257: f32 = 0.0;
    let mut t10258: f32 = 0.0;
    let mut t10259: f32 = 0.0;
    let mut t10260: f32 = 0.0;
    let mut t10261: f32 = 0.0;
    let mut t10262: f32 = 0.0;
    let mut t10263: f32 = 0.0;
    let mut t10264: f32 = 0.0;
    let mut t10265: f32 = 0.0;
    let mut t10266: f32 = 0.0;
    let mut t10267: f32 = 0.0;
    let mut t10268: f32 = 0.0;
    let mut t10269: f32 = 0.0;
    t9196 = (axis[0] * 16.0_f32);
    t9198 = (axis[2] * 16.0_f32);
    t9199 = (t9196 + origin[0]);
    t9201 = (t9198 + origin[2]);
    t9202 = (axis[0] * 16.0_f32);
    t9204 = (axis[2] * 16.0_f32);
    t9205 = (origin[0] - t9202);
    t9207 = (origin[2] - t9204);
    t9208 = terrain.height(t9199, t9201);
    t9209 = terrain.height(t9205, t9207);
    t9210 = (t9208 - t9209);
    t9211 = (t9210 * 0.03125_f32);
    t9212 = (t9211 * t9211);
    t9213 = (axis[0] * axis[0]);
    t9214 = (axis[2] * axis[2]);
    t9215 = (t9212 + t9213);
    t9216 = (t9215 + t9214);
    t9217 = sqrt(t9216);
    t9218 = (t9217 + 0.0010000000474974513_f32);
    t9219 = (axis[0] / t9218);
    t9220 = (t9211 / t9218);
    t9221 = (axis[2] / t9218);
    t9222 = (t9209 + t9208);
    t9223 = (t9222 * 0.5_f32);
    t9224 = (t9223 + 0.25_f32);
    t9225 = (t9220 * 0.0_f32);
    t9226 = (t9219 * 1.0_f32);
    t9227 = (0.0_f32 * t9219);
    t9228 = (t9225 - t9226);
    t9229 = (0.0_f32 * t9220);
    t9230 = (t9221 * 0.0_f32);
    t9231 = (t9221 * 1.0_f32);
    t9232 = (t9227 - t9230);
    t9233 = (t9231 - t9229);
    t9234 = (t9233 * t9233);
    t9235 = (t9232 * t9232);
    t9236 = (t9235 + t9234);
    t9237 = (t9228 * t9228);
    t9238 = (t9236 + t9237);
    t9239 = sqrt(t9238);
    t9240 = (t9239 + 0.0010000000474974513_f32);
    t9241 = (t9233 / t9240);
    t9242 = (t9232 / t9240);
    t9243 = (t9228 / t9240);
    t9244 = (t9242 * t9219);
    t9245 = (t9241 * t9220);
    t9246 = (t9241 * t9221);
    t9247 = (t9242 * t9221);
    t9248 = (t9244 - t9245);
    t9249 = (t9243 * t9220);
    t9250 = (t9243 * t9219);
    t9251 = (t9249 - t9247);
    t9252 = (t9246 - t9250);
    t9253 = (t9219 * 15.0_f32);
    t9255 = (t9221 * 15.0_f32);
    t9256 = (t9241 * 6.0_f32);
    t9258 = (t9243 * 6.0_f32);
    t9259 = (t9256 + origin[0]);
    t9261 = (t9258 + origin[2]);
    t9262 = (t9253 + t9259);
    t9264 = (t9255 + t9261);
    t9265 = (t9219 * 15.0_f32);
    t9267 = (t9221 * 15.0_f32);
    t9268 = (t9241 * 6.0_f32);
    t9270 = (t9243 * 6.0_f32);
    t9271 = (origin[0] - t9268);
    t9273 = (origin[2] - t9270);
    t9274 = (t9265 + t9271);
    t9276 = (t9267 + t9273);
    t9277 = (t9219 * 8.0_f32);
    t9279 = (t9221 * 8.0_f32);
    t9280 = (t9241 * 6.0_f32);
    t9282 = (t9243 * 6.0_f32);
    t9283 = (t9280 + origin[0]);
    t9285 = (t9282 + origin[2]);
    t9286 = (t9277 + t9283);
    t9288 = (t9279 + t9285);
    t9289 = (t9219 * 8.0_f32);
    t9291 = (t9221 * 8.0_f32);
    t9292 = (t9241 * 6.0_f32);
    t9294 = (t9243 * 6.0_f32);
    t9295 = (origin[0] - t9292);
    t9297 = (origin[2] - t9294);
    t9298 = (t9289 + t9295);
    t9300 = (t9291 + t9297);
    t9301 = (t9241 * 6.0_f32);
    t9303 = (t9243 * 6.0_f32);
    t9304 = (t9301 + origin[0]);
    t9306 = (t9303 + origin[2]);
    t9307 = (t9241 * 6.0_f32);
    t9309 = (t9243 * 6.0_f32);
    t9310 = (origin[0] - t9307);
    t9312 = (origin[2] - t9309);
    t9313 = (t9219 * 8.0_f32);
    t9315 = (t9221 * 8.0_f32);
    t9316 = (t9241 * 6.0_f32);
    t9318 = (t9243 * 6.0_f32);
    t9319 = (t9316 + origin[0]);
    t9321 = (t9318 + origin[2]);
    t9322 = (t9319 - t9313);
    t9324 = (t9321 - t9315);
    t9325 = (t9219 * 8.0_f32);
    t9327 = (t9221 * 8.0_f32);
    t9328 = (t9241 * 6.0_f32);
    t9330 = (t9243 * 6.0_f32);
    t9331 = (origin[0] - t9328);
    t9333 = (origin[2] - t9330);
    t9334 = (t9331 - t9325);
    t9336 = (t9333 - t9327);
    t9337 = (t9219 * 15.0_f32);
    t9339 = (t9221 * 15.0_f32);
    t9340 = (t9241 * 6.0_f32);
    t9342 = (t9243 * 6.0_f32);
    t9343 = (t9340 + origin[0]);
    t9345 = (t9342 + origin[2]);
    t9346 = (t9343 - t9337);
    t9348 = (t9345 - t9339);
    t9349 = (t9219 * 15.0_f32);
    t9351 = (t9221 * 15.0_f32);
    t9352 = (t9241 * 6.0_f32);
    t9354 = (t9243 * 6.0_f32);
    t9355 = (origin[0] - t9352);
    t9357 = (origin[2] - t9354);
    t9358 = (t9355 - t9349);
    t9360 = (t9357 - t9351);
    t9361 = terrain.height(t9262, t9264);
    t9362 = (t9262 - 0.0_f32);
    t9363 = (t9361 - 0.0_f32);
    t9364 = (t9264 - 0.0_f32);
    t9365 = (t9363 * 0.0_f32);
    t9366 = (t9362 * 0.0_f32);
    t9367 = (t9365 + t9366);
    t9368 = (t9364 * 0.0_f32);
    t9369 = (t9367 + t9368);
    t9370 = !(t9369 > 9.999999747378752e-05_f32);
    if t9370 {
    } else {
    }
    t9395 = terrain.height(t9274, t9276);
    t9396 = (t9274 - 0.0_f32);
    t9397 = (t9395 - 0.0_f32);
    t9398 = (t9276 - 0.0_f32);
    t9399 = (t9397 * 0.0_f32);
    t9400 = (t9396 * 0.0_f32);
    t9401 = (t9399 + t9400);
    t9402 = (t9398 * 0.0_f32);
    t9403 = (t9401 + t9402);
    t9404 = !(t9403 > 9.999999747378752e-05_f32);
    if t9404 {
    } else {
    }
    t9429 = terrain.height(t9286, t9288);
    t9430 = (t9286 - 0.0_f32);
    t9431 = (t9429 - 0.0_f32);
    t9432 = (t9288 - 0.0_f32);
    t9433 = (t9431 * 0.0_f32);
    t9434 = (t9430 * 0.0_f32);
    t9435 = (t9433 + t9434);
    t9436 = (t9432 * 0.0_f32);
    t9437 = (t9435 + t9436);
    t9438 = !(t9437 > 9.999999747378752e-05_f32);
    if t9438 {
    } else {
    }
    t9463 = terrain.height(t9298, t9300);
    t9464 = (t9298 - 0.0_f32);
    t9465 = (t9463 - 0.0_f32);
    t9466 = (t9300 - 0.0_f32);
    t9467 = (t9465 * 0.0_f32);
    t9468 = (t9464 * 0.0_f32);
    t9469 = (t9467 + t9468);
    t9470 = (t9466 * 0.0_f32);
    t9471 = (t9469 + t9470);
    t9472 = !(t9471 > 9.999999747378752e-05_f32);
    if t9472 {
    } else {
    }
    t9497 = terrain.height(t9304, t9306);
    t9498 = (t9304 - 0.0_f32);
    t9499 = (t9497 - 0.0_f32);
    t9500 = (t9306 - 0.0_f32);
    t9501 = (t9499 * 0.0_f32);
    t9502 = (t9498 * 0.0_f32);
    t9503 = (t9501 + t9502);
    t9504 = (t9500 * 0.0_f32);
    t9505 = (t9503 + t9504);
    t9506 = !(t9505 > 9.999999747378752e-05_f32);
    if t9506 {
    } else {
    }
    t9531 = terrain.height(t9310, t9312);
    t9532 = (t9310 - 0.0_f32);
    t9533 = (t9531 - 0.0_f32);
    t9534 = (t9312 - 0.0_f32);
    t9535 = (t9533 * 0.0_f32);
    t9536 = (t9532 * 0.0_f32);
    t9537 = (t9535 + t9536);
    t9538 = (t9534 * 0.0_f32);
    t9539 = (t9537 + t9538);
    t9540 = !(t9539 > 9.999999747378752e-05_f32);
    if t9540 {
    } else {
    }
    t9565 = terrain.height(t9322, t9324);
    t9566 = (t9322 - 0.0_f32);
    t9567 = (t9565 - 0.0_f32);
    t9568 = (t9324 - 0.0_f32);
    t9569 = (t9567 * 0.0_f32);
    t9570 = (t9566 * 0.0_f32);
    t9571 = (t9569 + t9570);
    t9572 = (t9568 * 0.0_f32);
    t9573 = (t9571 + t9572);
    t9574 = !(t9573 > 9.999999747378752e-05_f32);
    if t9574 {
    } else {
    }
    t9599 = terrain.height(t9334, t9336);
    t9600 = (t9334 - 0.0_f32);
    t9601 = (t9599 - 0.0_f32);
    t9602 = (t9336 - 0.0_f32);
    t9603 = (t9601 * 0.0_f32);
    t9604 = (t9600 * 0.0_f32);
    t9605 = (t9603 + t9604);
    t9606 = (t9602 * 0.0_f32);
    t9607 = (t9605 + t9606);
    t9608 = !(t9607 > 9.999999747378752e-05_f32);
    if t9608 {
    } else {
    }
    t9633 = terrain.height(t9346, t9348);
    t9634 = (t9346 - 0.0_f32);
    t9635 = (t9633 - 0.0_f32);
    t9636 = (t9348 - 0.0_f32);
    t9637 = (t9635 * 0.0_f32);
    t9638 = (t9634 * 0.0_f32);
    t9639 = (t9637 + t9638);
    t9640 = (t9636 * 0.0_f32);
    t9641 = (t9639 + t9640);
    t9642 = !(t9641 > 9.999999747378752e-05_f32);
    if t9642 {
    } else {
    }
    t9667 = terrain.height(t9358, t9360);
    t9668 = (t9358 - 0.0_f32);
    t9669 = (t9667 - 0.0_f32);
    t9670 = (t9360 - 0.0_f32);
    t9671 = (t9669 * 0.0_f32);
    t9672 = (t9668 * 0.0_f32);
    t9673 = (t9671 + t9672);
    t9674 = (t9670 * 0.0_f32);
    t9675 = (t9673 + t9674);
    t9676 = !(t9675 > 9.999999747378752e-05_f32);
    if t9676 {
    } else {
    }
    t9701 = (t9241 * 6.0_f32);
    t9702 = (t9242 * 6.0_f32);
    t9703 = (t9243 * 6.0_f32);
    t9704 = (t9219 * 16.0_f32);
    t9705 = (t9220 * 16.0_f32);
    t9706 = (t9221 * 16.0_f32);
    t9707 = (t9704 + origin[0]);
    t9708 = (t9705 + t9224);
    t9709 = (t9706 + origin[2]);
    t9710 = (t9701 + t9707);
    t9711 = (t9702 + t9708);
    t9712 = (t9703 + t9709);
    t9713 = (t9710 - 0.0_f32);
    t9714 = (t9711 - 0.0_f32);
    t9715 = (t9712 - 0.0_f32);
    t9716 = (t9241 * 6.0_f32);
    t9717 = (t9242 * 6.0_f32);
    t9718 = (t9243 * 6.0_f32);
    t9719 = (t9219 * 16.0_f32);
    t9720 = (t9220 * 16.0_f32);
    t9721 = (t9221 * 16.0_f32);
    t9722 = (t9719 + origin[0]);
    t9723 = (t9720 + t9224);
    t9724 = (t9721 + origin[2]);
    t9725 = (t9722 - t9716);
    t9726 = (t9723 - t9717);
    t9727 = (t9724 - t9718);
    t9728 = (t9725 - 0.0_f32);
    t9729 = (t9726 - 0.0_f32);
    t9730 = (t9727 - 0.0_f32);
    t9731 = (t9241 * 6.0_f32);
    t9732 = (t9242 * 6.0_f32);
    t9733 = (t9243 * 6.0_f32);
    t9734 = (t9219 * 16.0_f32);
    t9735 = (t9220 * 16.0_f32);
    t9736 = (t9221 * 16.0_f32);
    t9737 = (origin[0] - t9734);
    t9738 = (t9224 - t9735);
    t9739 = (origin[2] - t9736);
    t9740 = (t9731 + t9737);
    t9741 = (t9732 + t9738);
    t9742 = (t9733 + t9739);
    t9743 = (t9740 - 0.0_f32);
    t9744 = (t9741 - 0.0_f32);
    t9745 = (t9742 - 0.0_f32);
    t9746 = (t9241 * 6.0_f32);
    t9747 = (t9242 * 6.0_f32);
    t9748 = (t9243 * 6.0_f32);
    t9749 = (t9219 * 16.0_f32);
    t9750 = (t9220 * 16.0_f32);
    t9751 = (t9221 * 16.0_f32);
    t9752 = (origin[0] - t9749);
    t9753 = (t9224 - t9750);
    t9754 = (origin[2] - t9751);
    t9755 = (t9752 - t9746);
    t9756 = (t9753 - t9747);
    t9757 = (t9754 - t9748);
    t9758 = (t9755 - 0.0_f32);
    t9759 = (t9756 - 0.0_f32);
    t9760 = (t9757 - 0.0_f32);
    t9761 = (t9713 * 0.0_f32);
    t9762 = (t9714 * 0.0_f32);
    t9763 = (t9761 + t9762);
    t9764 = (t9715 * 0.0_f32);
    t9765 = (t9763 + t9764);
    t9766 = !(t9765 > 9.999999747378752e-05_f32);
    if t9766 {
    } else {
    }
    t9787 = (t9729 * 0.0_f32);
    t9788 = (t9728 * 0.0_f32);
    t9789 = (t9787 + t9788);
    t9790 = (t9730 * 0.0_f32);
    t9791 = (t9789 + t9790);
    t9792 = !(t9791 > 9.999999747378752e-05_f32);
    if t9792 {
    } else {
    }
    t9813 = (t9744 * 0.0_f32);
    t9814 = (t9743 * 0.0_f32);
    t9815 = (t9813 + t9814);
    t9816 = (t9745 * 0.0_f32);
    t9817 = (t9815 + t9816);
    t9818 = !(t9817 > 9.999999747378752e-05_f32);
    if t9818 {
    } else {
    }
    t9839 = (t9759 * 0.0_f32);
    t9840 = (t9758 * 0.0_f32);
    t9841 = (t9839 + t9840);
    t9842 = (t9760 * 0.0_f32);
    t9843 = (t9841 + t9842);
    t9844 = !(t9843 > 9.999999747378752e-05_f32);
    if t9844 {
    } else {
    }
    t9865 = (t9499 * 0.0_f32);
    t9866 = (t9498 * 0.0_f32);
    t9867 = (t9866 + t9865);
    t9868 = (t9500 * 0.0_f32);
    t9869 = (t9867 + t9868);
    t9870 = !(t9869 > 9.999999747378752e-05_f32);
    if t9870 {
    } else {
    }
    t9892 = (t9533 * 0.0_f32);
    t9893 = (t9532 * 0.0_f32);
    t9894 = (t9892 + t9893);
    t9895 = (t9534 * 0.0_f32);
    t9896 = (t9894 + t9895);
    t9897 = !(t9896 > 9.999999747378752e-05_f32);
    if t9897 {
    } else {
    }
    t9918 = (t9567 * 0.0_f32);
    t9919 = (t9566 * 0.0_f32);
    t9920 = (t9918 + t9919);
    t9921 = (t9568 * 0.0_f32);
    t9922 = (t9920 + t9921);
    t9923 = !(t9922 > 9.999999747378752e-05_f32);
    if t9923 {
    } else {
    }
    t9944 = (t9601 * 0.0_f32);
    t9945 = (t9600 * 0.0_f32);
    t9946 = (t9944 + t9945);
    t9947 = (t9602 * 0.0_f32);
    t9948 = (t9946 + t9947);
    t9949 = !(t9948 > 9.999999747378752e-05_f32);
    if t9949 {
    } else {
    }
    t9972 = (t9219 * 16.0_f32);
    t9973 = (t9220 * 16.0_f32);
    t9974 = (t9221 * 16.0_f32);
    t9975 = (t9251 * 0.6000000238418579_f32);
    t9976 = (t9252 * 0.6000000238418579_f32);
    t9977 = (t9248 * 0.6000000238418579_f32);
    t9978 = (t9241 * 0.4000000059604645_f32);
    t9979 = (t9242 * 0.4000000059604645_f32);
    t9980 = (t9243 * 0.4000000059604645_f32);
    t9981 = (t9251 * 0.6000000238418579_f32);
    t9982 = (t9252 * 0.6000000238418579_f32);
    t9983 = (t9248 * 0.6000000238418579_f32);
    t9984 = (t9241 * 6.0_f32);
    t9985 = (t9242 * 6.0_f32);
    t9986 = (t9243 * 6.0_f32);
    t9987 = (t9984 + origin[0]);
    t9988 = (t9985 + t9224);
    t9989 = (t9986 + origin[2]);
    t9990 = (t9981 + t9987);
    t9991 = (t9982 + t9988);
    t9992 = (t9983 + t9989);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 144,
        points: vec![
            [t9990, t9991, t9992],
            [t9978, t9979, t9980],
            [t9975, t9976, t9977],
            [t9972, t9973, t9974],
        ],
    });
    t9993 = (t9219 * 16.0_f32);
    t9994 = (t9220 * 16.0_f32);
    t9995 = (t9221 * 16.0_f32);
    t9996 = (t9251 * 0.6000000238418579_f32);
    t9997 = (t9252 * 0.6000000238418579_f32);
    t9998 = (t9248 * 0.6000000238418579_f32);
    t9999 = (t9241 * 0.4000000059604645_f32);
    t10000 = (t9242 * 0.4000000059604645_f32);
    t10001 = (t9243 * 0.4000000059604645_f32);
    t10002 = (t9251 * 0.6000000238418579_f32);
    t10003 = (t9252 * 0.6000000238418579_f32);
    t10004 = (t9248 * 0.6000000238418579_f32);
    t10005 = (t9241 * 6.0_f32);
    t10006 = (t9242 * 6.0_f32);
    t10007 = (t9243 * 6.0_f32);
    t10008 = (origin[0] - t10005);
    t10009 = (t9224 - t10006);
    t10010 = (origin[2] - t10007);
    t10011 = (t10002 + t10008);
    t10012 = (t10003 + t10009);
    t10013 = (t10004 + t10010);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 144,
        points: vec![
            [t10011, t10012, t10013],
            [t9999, t10000, t10001],
            [t9996, t9997, t9998],
            [t9993, t9994, t9995],
        ],
    });
    t10014 = (t9251 * 0.625_f32);
    t10015 = (t9252 * 0.625_f32);
    t10016 = (t9248 * 0.625_f32);
    t10017 = (t9219 * 2.0_f32);
    t10018 = (t9220 * 2.0_f32);
    t10019 = (t9221 * 2.0_f32);
    t10020 = (t10017 - t10014);
    t10021 = (t10018 - t10015);
    t10022 = (t10019 - t10016);
    t10023 = (t9251 * 0.6000000238418579_f32);
    t10024 = (t9252 * 0.6000000238418579_f32);
    t10025 = (t9248 * 0.6000000238418579_f32);
    t10026 = (t9241 * 0.4000000059604645_f32);
    t10027 = (t9242 * 0.4000000059604645_f32);
    t10028 = (t9243 * 0.4000000059604645_f32);
    t10029 = (t9219 * 18.0_f32);
    t10030 = (t9220 * 18.0_f32);
    t10031 = (t9221 * 18.0_f32);
    t10032 = (t9251 * 0.02500000037252903_f32);
    t10033 = (t9252 * 0.02500000037252903_f32);
    t10034 = (t9248 * 0.02500000037252903_f32);
    t10035 = (t9241 * 6.0_f32);
    t10036 = (t9242 * 6.0_f32);
    t10037 = (t9243 * 6.0_f32);
    t10038 = (t10035 + origin[0]);
    t10039 = (t10036 + t9224);
    t10040 = (t10037 + origin[2]);
    t10041 = (t10038 - t10032);
    t10042 = (t10039 - t10033);
    t10043 = (t10040 - t10034);
    t10044 = (t10029 + t10041);
    t10045 = (t10030 + t10042);
    t10046 = (t10031 + t10043);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 144,
        points: vec![
            [t10044, t10045, t10046],
            [t10026, t10027, t10028],
            [t10023, t10024, t10025],
            [t10020, t10021, t10022],
        ],
    });
    t10047 = (t9251 * 0.625_f32);
    t10048 = (t9252 * 0.625_f32);
    t10049 = (t9248 * 0.625_f32);
    t10050 = (t9219 * 2.0_f32);
    t10051 = (t9220 * 2.0_f32);
    t10052 = (t9221 * 2.0_f32);
    t10053 = (t10050 - t10047);
    t10054 = (t10051 - t10048);
    t10055 = (t10052 - t10049);
    t10056 = (t9251 * 0.6000000238418579_f32);
    t10057 = (t9252 * 0.6000000238418579_f32);
    t10058 = (t9248 * 0.6000000238418579_f32);
    t10059 = (t9241 * 0.4000000059604645_f32);
    t10060 = (t9242 * 0.4000000059604645_f32);
    t10061 = (t9243 * 0.4000000059604645_f32);
    t10062 = (t9219 * 18.0_f32);
    t10063 = (t9220 * 18.0_f32);
    t10064 = (t9221 * 18.0_f32);
    t10065 = (t9251 * 0.02500000037252903_f32);
    t10066 = (t9252 * 0.02500000037252903_f32);
    t10067 = (t9248 * 0.02500000037252903_f32);
    t10068 = (t9241 * 6.0_f32);
    t10069 = (t9242 * 6.0_f32);
    t10070 = (t9243 * 6.0_f32);
    t10071 = (origin[0] - t10068);
    t10072 = (t9224 - t10069);
    t10073 = (origin[2] - t10070);
    t10074 = (t10071 - t10065);
    t10075 = (t10072 - t10066);
    t10076 = (t10073 - t10067);
    t10077 = (t10062 + t10074);
    t10078 = (t10063 + t10075);
    t10079 = (t10064 + t10076);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 144,
        points: vec![
            [t10077, t10078, t10079],
            [t10059, t10060, t10061],
            [t10056, t10057, t10058],
            [t10053, t10054, t10055],
        ],
    });
    t10080 = (t9251 * 0.625_f32);
    t10081 = (t9252 * 0.625_f32);
    t10082 = (t9248 * 0.625_f32);
    t10083 = (t9219 * 2.0_f32);
    t10084 = (t9220 * 2.0_f32);
    t10085 = (t9221 * 2.0_f32);
    t10086 = (t10080 + t10083);
    t10087 = (t10081 + t10084);
    t10088 = (t10082 + t10085);
    t10089 = (t9251 * 0.6000000238418579_f32);
    t10090 = (t9252 * 0.6000000238418579_f32);
    t10091 = (t9248 * 0.6000000238418579_f32);
    t10092 = (t9241 * 0.4000000059604645_f32);
    t10093 = (t9242 * 0.4000000059604645_f32);
    t10094 = (t9243 * 0.4000000059604645_f32);
    t10095 = (t9219 * 18.0_f32);
    t10096 = (t9220 * 18.0_f32);
    t10097 = (t9221 * 18.0_f32);
    t10098 = (t9251 * 0.02500000037252903_f32);
    t10099 = (t9252 * 0.02500000037252903_f32);
    t10100 = (t9248 * 0.02500000037252903_f32);
    t10101 = (t9241 * 6.0_f32);
    t10102 = (t9242 * 6.0_f32);
    t10103 = (t9243 * 6.0_f32);
    t10104 = (t10101 + origin[0]);
    t10105 = (t10102 + t9224);
    t10106 = (t10103 + origin[2]);
    t10107 = (t10104 - t10098);
    t10108 = (t10105 - t10099);
    t10109 = (t10106 - t10100);
    t10110 = (t10107 - t10095);
    t10111 = (t10108 - t10096);
    t10112 = (t10109 - t10097);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 144,
        points: vec![
            [t10110, t10111, t10112],
            [t10092, t10093, t10094],
            [t10089, t10090, t10091],
            [t10086, t10087, t10088],
        ],
    });
    t10113 = (t9251 * 0.625_f32);
    t10114 = (t9252 * 0.625_f32);
    t10115 = (t9248 * 0.625_f32);
    t10116 = (t9219 * 2.0_f32);
    t10117 = (t9220 * 2.0_f32);
    t10118 = (t9221 * 2.0_f32);
    t10119 = (t10113 + t10116);
    t10120 = (t10114 + t10117);
    t10121 = (t10115 + t10118);
    t10122 = (t9251 * 0.6000000238418579_f32);
    t10123 = (t9252 * 0.6000000238418579_f32);
    t10124 = (t9248 * 0.6000000238418579_f32);
    t10125 = (t9241 * 0.4000000059604645_f32);
    t10126 = (t9242 * 0.4000000059604645_f32);
    t10127 = (t9243 * 0.4000000059604645_f32);
    t10128 = (t9219 * 18.0_f32);
    t10129 = (t9220 * 18.0_f32);
    t10130 = (t9221 * 18.0_f32);
    t10131 = (t9251 * 0.02500000037252903_f32);
    t10132 = (t9252 * 0.02500000037252903_f32);
    t10133 = (t9248 * 0.02500000037252903_f32);
    t10134 = (t9241 * 6.0_f32);
    t10135 = (t9242 * 6.0_f32);
    t10136 = (t9243 * 6.0_f32);
    t10137 = (origin[0] - t10134);
    t10138 = (t9224 - t10135);
    t10139 = (origin[2] - t10136);
    t10140 = (t10137 - t10131);
    t10141 = (t10138 - t10132);
    t10142 = (t10139 - t10133);
    t10143 = (t10140 - t10128);
    t10144 = (t10141 - t10129);
    t10145 = (t10142 - t10130);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 144,
        points: vec![
            [t10143, t10144, t10145],
            [t10125, t10126, t10127],
            [t10122, t10123, t10124],
            [t10119, t10120, t10121],
        ],
    });
    t10146 = (t9241 * 6.0_f32);
    t10147 = (t9242 * 6.0_f32);
    t10148 = (t9243 * 6.0_f32);
    t10149 = (t9219 * 8.0_f32);
    t10150 = (t9220 * 8.0_f32);
    t10151 = (t9221 * 8.0_f32);
    t10152 = (t10149 + origin[0]);
    t10153 = (t10150 + t9224);
    t10154 = (t10151 + origin[2]);
    t10155 = (t10146 + t10152);
    t10156 = (t10147 + t10153);
    t10157 = (t10148 + t10154);
    t10158 = (t9219 * 0.4000000059604645_f32);
    t10159 = (t9220 * 0.4000000059604645_f32);
    t10160 = (t9221 * 0.4000000059604645_f32);
    t10161 = (t10156 * 0.5_f32);
    t10162 = (t10161 / t9252);
    t10163 = (t9251 * t10162);
    t10164 = (t9252 * t10162);
    t10165 = (t9248 * t10162);
    t10166 = (t9241 * 0.4000000059604645_f32);
    t10167 = (t9242 * 0.4000000059604645_f32);
    t10168 = (t9243 * 0.4000000059604645_f32);
    t10169 = (t10156 * 0.5_f32);
    t10170 = (t10169 / t9252);
    t10171 = (t9251 * t10170);
    t10172 = (t9252 * t10170);
    t10173 = (t9248 * t10170);
    t10174 = (t10155 - t10171);
    t10175 = (t10156 - t10172);
    t10176 = (t10157 - t10173);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 144,
        points: vec![
            [t10174, t10175, t10176],
            [t10166, t10167, t10168],
            [t10163, t10164, t10165],
            [t10158, t10159, t10160],
        ],
    });
    t10177 = (t9241 * 6.0_f32);
    t10178 = (t9242 * 6.0_f32);
    t10179 = (t9243 * 6.0_f32);
    t10180 = (t9219 * 8.0_f32);
    t10181 = (t9220 * 8.0_f32);
    t10182 = (t9221 * 8.0_f32);
    t10183 = (t10180 + origin[0]);
    t10184 = (t10181 + t9224);
    t10185 = (t10182 + origin[2]);
    t10186 = (t10183 - t10177);
    t10187 = (t10184 - t10178);
    t10188 = (t10185 - t10179);
    t10189 = (t9219 * 0.4000000059604645_f32);
    t10190 = (t9220 * 0.4000000059604645_f32);
    t10191 = (t9221 * 0.4000000059604645_f32);
    t10192 = (t10187 * 0.5_f32);
    t10193 = (t10192 / t9252);
    t10194 = (t9251 * t10193);
    t10195 = (t9252 * t10193);
    t10196 = (t9248 * t10193);
    t10197 = (t9241 * 0.4000000059604645_f32);
    t10198 = (t9242 * 0.4000000059604645_f32);
    t10199 = (t9243 * 0.4000000059604645_f32);
    t10200 = (t10187 * 0.5_f32);
    t10201 = (t10200 / t9252);
    t10202 = (t9251 * t10201);
    t10203 = (t9252 * t10201);
    t10204 = (t9248 * t10201);
    t10205 = (t10186 - t10202);
    t10206 = (t10187 - t10203);
    t10207 = (t10188 - t10204);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 144,
        points: vec![
            [t10205, t10206, t10207],
            [t10197, t10198, t10199],
            [t10194, t10195, t10196],
            [t10189, t10190, t10191],
        ],
    });
    t10208 = (t9241 * 6.0_f32);
    t10209 = (t9242 * 6.0_f32);
    t10210 = (t9243 * 6.0_f32);
    t10211 = (t9219 * 8.0_f32);
    t10212 = (t9220 * 8.0_f32);
    t10213 = (t9221 * 8.0_f32);
    t10214 = (origin[0] - t10211);
    t10215 = (t9224 - t10212);
    t10216 = (origin[2] - t10213);
    t10217 = (t10208 + t10214);
    t10218 = (t10209 + t10215);
    t10219 = (t10210 + t10216);
    t10220 = (t9219 * 0.4000000059604645_f32);
    t10221 = (t9220 * 0.4000000059604645_f32);
    t10222 = (t9221 * 0.4000000059604645_f32);
    t10223 = (t10218 * 0.5_f32);
    t10224 = (t10223 / t9252);
    t10225 = (t9251 * t10224);
    t10226 = (t9252 * t10224);
    t10227 = (t9248 * t10224);
    t10228 = (t9241 * 0.4000000059604645_f32);
    t10229 = (t9242 * 0.4000000059604645_f32);
    t10230 = (t9243 * 0.4000000059604645_f32);
    t10231 = (t10218 * 0.5_f32);
    t10232 = (t10231 / t9252);
    t10233 = (t9251 * t10232);
    t10234 = (t9252 * t10232);
    t10235 = (t9248 * t10232);
    t10236 = (t10217 - t10233);
    t10237 = (t10218 - t10234);
    t10238 = (t10219 - t10235);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 144,
        points: vec![
            [t10236, t10237, t10238],
            [t10228, t10229, t10230],
            [t10225, t10226, t10227],
            [t10220, t10221, t10222],
        ],
    });
    t10239 = (t9241 * 6.0_f32);
    t10240 = (t9242 * 6.0_f32);
    t10241 = (t9243 * 6.0_f32);
    t10242 = (t9219 * 8.0_f32);
    t10243 = (t9220 * 8.0_f32);
    t10244 = (t9221 * 8.0_f32);
    t10245 = (origin[0] - t10242);
    t10246 = (t9224 - t10243);
    t10247 = (origin[2] - t10244);
    t10248 = (t10245 - t10239);
    t10249 = (t10246 - t10240);
    t10250 = (t10247 - t10241);
    t10251 = (t9219 * 0.4000000059604645_f32);
    t10252 = (t9220 * 0.4000000059604645_f32);
    t10253 = (t9221 * 0.4000000059604645_f32);
    t10254 = (t10249 * 0.5_f32);
    t10255 = (t10254 / t9252);
    t10256 = (t9251 * t10255);
    t10257 = (t9252 * t10255);
    t10258 = (t9248 * t10255);
    t10259 = (t9241 * 0.4000000059604645_f32);
    t10260 = (t9242 * 0.4000000059604645_f32);
    t10261 = (t9243 * 0.4000000059604645_f32);
    t10262 = (t10249 * 0.5_f32);
    t10263 = (t10262 / t9252);
    t10264 = (t9251 * t10263);
    t10265 = (t9252 * t10263);
    t10266 = (t9248 * t10263);
    t10267 = (t10248 - t10264);
    t10268 = (t10249 - t10265);
    t10269 = (t10250 - t10266);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 144,
        points: vec![
            [t10267, t10268, t10269],
            [t10259, t10260, t10261],
            [t10256, t10257, t10258],
            [t10251, t10252, t10253],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 1,
        points: vec![
            [t9743, t9744, t9745],
            [t9713, t9714, t9715],
            [t9728, t9729, t9730],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 1,
        points: vec![
            [t9728, t9729, t9730],
            [t9758, t9759, t9760],
            [t9743, t9744, t9745],
        ],
    });
}

pub fn kind_19(
    kind: u8,
    terrain: &Terrain,
    origin: V3,
    axis: V3,
    water: f32,
    rng: &mut RandomState,
    out: &mut Vec<Primitive>,
) {
    let mut t10270: f32 = 0.0;
    let mut t10271: f32 = 0.0;
    let mut t10272: f32 = 0.0;
    let mut t10273: f32 = 0.0;
    let mut t10274: f32 = 0.0;
    let mut t10275: f32 = 0.0;
    let mut t10276: f32 = 0.0;
    let mut t10277: f32 = 0.0;
    let mut t10278: f32 = 0.0;
    let mut t10279: f32 = 0.0;
    let mut t10280: f32 = 0.0;
    let mut t10281: f32 = 0.0;
    let mut t10282: f32 = 0.0;
    let mut t10283: f32 = 0.0;
    let mut t10284: f32 = 0.0;
    let mut t10285: f32 = 0.0;
    let mut t10286: f32 = 0.0;
    let mut t10287: f32 = 0.0;
    let mut t10288: f32 = 0.0;
    let mut t10289: f32 = 0.0;
    let mut t10290: f32 = 0.0;
    let mut t10291: f32 = 0.0;
    let mut t10292: f32 = 0.0;
    let mut t10293: f32 = 0.0;
    let mut t10294: f32 = 0.0;
    let mut t10295: f32 = 0.0;
    let mut t10296: f32 = 0.0;
    let mut t10297: f32 = 0.0;
    let mut t10298: f32 = 0.0;
    let mut t10299: f32 = 0.0;
    let mut t10300: f32 = 0.0;
    let mut t10301: f32 = 0.0;
    let mut t10302: f32 = 0.0;
    let mut t10303: f32 = 0.0;
    let mut t10304: f32 = 0.0;
    let mut t10305: f32 = 0.0;
    let mut t10306: f32 = 0.0;
    let mut t10307: f32 = 0.0;
    let mut t10308: f32 = 0.0;
    let mut t10309: f32 = 0.0;
    let mut t10310: f32 = 0.0;
    let mut t10311: f32 = 0.0;
    let mut t10312: f32 = 0.0;
    let mut t10313: f32 = 0.0;
    let mut t10314: f32 = 0.0;
    let mut t10315: f32 = 0.0;
    let mut t10316: f32 = 0.0;
    let mut t10317: f32 = 0.0;
    let mut t10318: f32 = 0.0;
    let mut t10319: f32 = 0.0;
    let mut t10320: f32 = 0.0;
    let mut t10321: f32 = 0.0;
    let mut t10322: f32 = 0.0;
    let mut t10323: f32 = 0.0;
    let mut t10324: f32 = 0.0;
    let mut t10325: f32 = 0.0;
    let mut t10326: f32 = 0.0;
    let mut t10327: f32 = 0.0;
    let mut t10328: f32 = 0.0;
    let mut t10329: f32 = 0.0;
    let mut t10330: f32 = 0.0;
    let mut t10331: f32 = 0.0;
    let mut t10332: f32 = 0.0;
    let mut t10333: f32 = 0.0;
    let mut t10334: f32 = 0.0;
    let mut t10335: f32 = 0.0;
    let mut t10336: f32 = 0.0;
    let mut t10337: f32 = 0.0;
    let mut t10338: f32 = 0.0;
    let mut t10339: f32 = 0.0;
    let mut t10340: f32 = 0.0;
    let mut t10341: f32 = 0.0;
    let mut t10342: f32 = 0.0;
    let mut t10343: f32 = 0.0;
    let mut t10344: f32 = 0.0;
    let mut t10345: f32 = 0.0;
    let mut t10346: f32 = 0.0;
    let mut t10347: f32 = 0.0;
    let mut t10348: f32 = 0.0;
    let mut t10349: f32 = 0.0;
    let mut t10350: f32 = 0.0;
    let mut t10351: f32 = 0.0;
    let mut t10352: f32 = 0.0;
    let mut t10353: f32 = 0.0;
    let mut t10354: f32 = 0.0;
    let mut t10355: f32 = 0.0;
    let mut t10356: f32 = 0.0;
    let mut t10357: f32 = 0.0;
    let mut t10358: f32 = 0.0;
    let mut t10359: f32 = 0.0;
    let mut t10360: f32 = 0.0;
    let mut t10361: f32 = 0.0;
    let mut t10362: f32 = 0.0;
    let mut t10363: f32 = 0.0;
    let mut t10364: f32 = 0.0;
    let mut t10365: f32 = 0.0;
    let mut t10366: f32 = 0.0;
    let mut t10367: f32 = 0.0;
    let mut t10368: f32 = 0.0;
    let mut t10369: f32 = 0.0;
    let mut t10370: f32 = 0.0;
    let mut t10371: f32 = 0.0;
    let mut t10372: f32 = 0.0;
    let mut t10373: f32 = 0.0;
    let mut t10374: f32 = 0.0;
    let mut t10375: f32 = 0.0;
    let mut t10376: f32 = 0.0;
    let mut t10377: f32 = 0.0;
    let mut t10378: f32 = 0.0;
    let mut t10379: f32 = 0.0;
    let mut t10380: f32 = 0.0;
    let mut t10381: f32 = 0.0;
    let mut t10382: f32 = 0.0;
    let mut t10383: f32 = 0.0;
    let mut t10384: f32 = 0.0;
    let mut t10385: f32 = 0.0;
    let mut t10386: f32 = 0.0;
    let mut t10387: f32 = 0.0;
    let mut t10388: f32 = 0.0;
    let mut t10389: f32 = 0.0;
    let mut t10390: f32 = 0.0;
    let mut t10391: f32 = 0.0;
    let mut t10392: f32 = 0.0;
    let mut t10393: f32 = 0.0;
    let mut t10394: f32 = 0.0;
    let mut t10395: f32 = 0.0;
    let mut t10396: f32 = 0.0;
    let mut t10397: f32 = 0.0;
    let mut t10398: f32 = 0.0;
    let mut t10399: f32 = 0.0;
    let mut t10400: f32 = 0.0;
    let mut t10401: f32 = 0.0;
    let mut t10402: f32 = 0.0;
    let mut t10403: f32 = 0.0;
    let mut t10404: f32 = 0.0;
    let mut t10405: f32 = 0.0;
    let mut t10406: f32 = 0.0;
    let mut t10407: f32 = 0.0;
    let mut t10408: f32 = 0.0;
    let mut t10409: f32 = 0.0;
    let mut t10410: f32 = 0.0;
    let mut t10411: f32 = 0.0;
    let mut t10412: f32 = 0.0;
    let mut t10413: f32 = 0.0;
    let mut t10414: f32 = 0.0;
    let mut t10415: f32 = 0.0;
    let mut t10416: f32 = 0.0;
    let mut t10417: bool = false;
    let mut t10442: f32 = 0.0;
    let mut t10443: f32 = 0.0;
    let mut t10444: f32 = 0.0;
    let mut t10445: f32 = 0.0;
    let mut t10446: f32 = 0.0;
    let mut t10447: f32 = 0.0;
    let mut t10448: f32 = 0.0;
    let mut t10449: f32 = 0.0;
    let mut t10450: bool = false;
    let mut t10475: f32 = 0.0;
    let mut t10476: f32 = 0.0;
    let mut t10477: f32 = 0.0;
    let mut t10478: f32 = 0.0;
    let mut t10479: f32 = 0.0;
    let mut t10480: f32 = 0.0;
    let mut t10481: f32 = 0.0;
    let mut t10482: f32 = 0.0;
    let mut t10483: bool = false;
    let mut t10508: f32 = 0.0;
    let mut t10509: f32 = 0.0;
    let mut t10510: f32 = 0.0;
    let mut t10511: f32 = 0.0;
    let mut t10512: f32 = 0.0;
    let mut t10513: f32 = 0.0;
    let mut t10514: f32 = 0.0;
    let mut t10515: f32 = 0.0;
    let mut t10516: bool = false;
    let mut t10541: f32 = 0.0;
    let mut t10542: f32 = 0.0;
    let mut t10543: f32 = 0.0;
    let mut t10544: f32 = 0.0;
    let mut t10545: f32 = 0.0;
    let mut t10546: f32 = 0.0;
    let mut t10547: f32 = 0.0;
    let mut t10548: f32 = 0.0;
    let mut t10549: bool = false;
    let mut t10574: f32 = 0.0;
    let mut t10575: f32 = 0.0;
    let mut t10576: f32 = 0.0;
    let mut t10577: f32 = 0.0;
    let mut t10578: f32 = 0.0;
    let mut t10579: f32 = 0.0;
    let mut t10580: f32 = 0.0;
    let mut t10581: f32 = 0.0;
    let mut t10582: bool = false;
    let mut t10607: f32 = 0.0;
    let mut t10608: f32 = 0.0;
    let mut t10609: f32 = 0.0;
    let mut t10610: f32 = 0.0;
    let mut t10611: f32 = 0.0;
    let mut t10612: f32 = 0.0;
    let mut t10613: f32 = 0.0;
    let mut t10614: f32 = 0.0;
    let mut t10615: bool = false;
    let mut t10640: f32 = 0.0;
    let mut t10641: f32 = 0.0;
    let mut t10642: f32 = 0.0;
    let mut t10643: f32 = 0.0;
    let mut t10644: f32 = 0.0;
    let mut t10645: f32 = 0.0;
    let mut t10646: f32 = 0.0;
    let mut t10647: f32 = 0.0;
    let mut t10648: bool = false;
    let mut t10673: f32 = 0.0;
    t10270 = terrain.height(origin[0], origin[2]);
    t10271 = (axis[0] * 1.0_f32);
    t10272 = (axis[1] * 0.0_f32);
    t10273 = (0.0_f32 * axis[0]);
    t10274 = (0.0_f32 * axis[1]);
    t10275 = (t10272 - t10271);
    t10276 = (axis[2] * 1.0_f32);
    t10277 = (axis[2] * 0.0_f32);
    t10278 = (t10276 - t10274);
    t10279 = (t10273 - t10277);
    t10280 = (t10278 * t10278);
    t10281 = (t10279 * t10279);
    t10282 = (t10281 + t10280);
    t10283 = (t10275 * t10275);
    t10284 = (t10282 + t10283);
    t10285 = sqrt(t10284);
    t10286 = (t10285 + 0.0010000000474974513_f32);
    t10287 = (t10278 / t10286);
    t10288 = (t10279 / t10286);
    t10289 = (t10275 / t10286);
    t10290 = (t10288 * axis[0]);
    t10291 = (t10287 * axis[1]);
    t10292 = (t10287 * axis[2]);
    t10293 = (t10288 * axis[2]);
    t10294 = (t10290 - t10291);
    t10295 = (t10289 * axis[1]);
    t10296 = (t10289 * axis[0]);
    t10297 = (t10295 - t10293);
    t10298 = (t10292 - t10296);
    t10299 = (axis[0] * 0.30000001192092896_f32);
    t10300 = (axis[1] * 0.30000001192092896_f32);
    t10301 = (axis[2] * 0.30000001192092896_f32);
    t10302 = (t10297 * 7.0_f32);
    t10303 = (t10298 * 7.0_f32);
    t10304 = (t10294 * 7.0_f32);
    t10305 = (t10287 * 0.30000001192092896_f32);
    t10306 = (t10288 * 0.30000001192092896_f32);
    t10307 = (t10289 * 0.30000001192092896_f32);
    t10308 = (t10297 * 6.0_f32);
    t10309 = (t10298 * 6.0_f32);
    t10310 = (t10294 * 6.0_f32);
    t10311 = (t10308 + origin[0]);
    t10312 = (t10309 + t10270);
    t10313 = (t10310 + origin[2]);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 164,
        points: vec![
            [t10311, t10312, t10313],
            [t10305, t10306, t10307],
            [t10302, t10303, t10304],
            [t10299, t10300, t10301],
        ],
    });
    t10314 = 20.0_f32;
    t10315 = 0.0_f32;
    while (t10314 > 5.0_f32) {
        t10316 = (25.0_f32 - t10314);
        rng.cursor = rng.cursor.wrapping_add(2);
        t10317 = (t10316 * 0.25_f32);
        t10318 = rng.table[usize::from(rng.cursor.wrapping_add(255))];
        t10319 = (t10318 * t10317);
        t10320 = (t10319 * t10317);
        t10321 = (t10320 / 25.0_f32);
        t10322 = (t10317 - t10321);
        t10323 = rng.table[usize::from(rng.cursor.wrapping_add(0))];
        t10324 = (t10323 * 0.5_f32);
        t10325 = (t10324 + t10315);
        t10326 = cos(t10325);
        t10327 = sin(t10325);
        t10328 = (t10325 + 0.800000011920929_f32);
        t10329 = cos(t10328);
        t10330 = sin(t10328);
        t10331 = (t10297 * t10314);
        t10332 = (t10298 * t10314);
        t10333 = (t10294 * t10314);
        t10334 = (t10331 + origin[0]);
        t10335 = (t10332 + t10270);
        t10336 = (t10333 + origin[2]);
        t10337 = (t10322 * 0.5_f32);
        t10338 = (t10297 * 2.0_f32);
        t10339 = (t10298 * 2.0_f32);
        t10340 = (t10294 * 2.0_f32);
        t10341 = (axis[0] * t10327);
        t10342 = (axis[1] * t10327);
        t10343 = (axis[2] * t10327);
        t10344 = (t10287 * t10326);
        t10345 = (t10288 * t10326);
        t10346 = (t10289 * t10326);
        t10347 = (t10341 + t10344);
        t10348 = (t10342 + t10345);
        t10349 = (t10343 + t10346);
        t10350 = (t10347 * t10337);
        t10351 = (t10348 * t10337);
        t10352 = (t10349 * t10337);
        t10353 = (t10350 + t10334);
        t10354 = (t10351 + t10335);
        t10355 = (t10352 + t10336);
        t10356 = (t10353 - t10338);
        t10357 = (t10354 - t10339);
        t10358 = (t10355 - t10340);
        t10359 = (t10297 * 2.0_f32);
        t10360 = (t10298 * 2.0_f32);
        t10361 = (t10294 * 2.0_f32);
        t10362 = (axis[0] * t10330);
        t10363 = (axis[1] * t10330);
        t10364 = (axis[2] * t10330);
        t10365 = (t10287 * t10329);
        t10366 = (t10288 * t10329);
        t10367 = (t10289 * t10329);
        t10368 = (t10362 + t10365);
        t10369 = (t10363 + t10366);
        t10370 = (t10364 + t10367);
        t10371 = (t10368 * t10337);
        t10372 = (t10369 * t10337);
        t10373 = (t10370 * t10337);
        t10374 = (t10371 + t10334);
        t10375 = (t10372 + t10335);
        t10376 = (t10373 + t10336);
        t10377 = (t10374 - t10359);
        t10378 = (t10375 - t10360);
        t10379 = (t10376 - t10361);
        t10380 = (t10297 * 3.0_f32);
        t10381 = (t10298 * 3.0_f32);
        t10382 = (t10294 * 3.0_f32);
        t10383 = (t10330 + t10327);
        t10384 = (t10383 * 0.5_f32);
        t10385 = (axis[0] * t10384);
        t10386 = (axis[1] * t10384);
        t10387 = (axis[2] * t10384);
        t10388 = (t10329 + t10326);
        t10389 = (t10388 * 0.5_f32);
        t10390 = (t10287 * t10389);
        t10391 = (t10288 * t10389);
        t10392 = (t10289 * t10389);
        t10393 = (t10385 + t10390);
        t10394 = (t10386 + t10391);
        t10395 = (t10387 + t10392);
        t10396 = (t10393 * t10322);
        t10397 = (t10394 * t10322);
        t10398 = (t10395 * t10322);
        t10399 = (t10396 + t10334);
        t10400 = (t10397 + t10335);
        t10401 = (t10398 + t10336);
        t10402 = (t10399 - t10380);
        t10403 = (t10400 - t10381);
        t10404 = (t10401 - t10382);
        t10405 = terrain.height(t10334, t10336);
        t10406 = terrain.height(t10356, t10358);
        t10407 = terrain.height(t10377, t10379);
        t10408 = terrain.height(t10402, t10404);
        t10409 = (t10334 - 0.0_f32);
        t10410 = (t10335 - 0.0_f32);
        t10411 = (t10336 - 0.0_f32);
        t10412 = (t10410 * 0.0_f32);
        t10413 = (t10409 * 0.0_f32);
        t10414 = (t10413 + t10412);
        t10415 = (t10411 * 0.0_f32);
        t10416 = (t10414 + t10415);
        t10417 = !(t10416 > 9.999999747378752e-05_f32);
        if t10417 {
        } else {
        }
        t10442 = (t10356 - 0.0_f32);
        t10443 = (t10357 - 0.0_f32);
        t10444 = (t10358 - 0.0_f32);
        t10445 = (t10443 * 0.0_f32);
        t10446 = (t10442 * 0.0_f32);
        t10447 = (t10446 + t10445);
        t10448 = (t10444 * 0.0_f32);
        t10449 = (t10447 + t10448);
        t10450 = !(t10449 > 9.999999747378752e-05_f32);
        if t10450 {
        } else {
        }
        t10475 = (t10377 - 0.0_f32);
        t10476 = (t10378 - 0.0_f32);
        t10477 = (t10379 - 0.0_f32);
        t10478 = (t10476 * 0.0_f32);
        t10479 = (t10475 * 0.0_f32);
        t10480 = (t10479 + t10478);
        t10481 = (t10477 * 0.0_f32);
        t10482 = (t10480 + t10481);
        t10483 = !(t10482 > 9.999999747378752e-05_f32);
        if t10483 {
        } else {
        }
        t10508 = (t10402 - 0.0_f32);
        t10509 = (t10403 - 0.0_f32);
        t10510 = (t10404 - 0.0_f32);
        t10511 = (t10509 * 0.0_f32);
        t10512 = (t10508 * 0.0_f32);
        t10513 = (t10512 + t10511);
        t10514 = (t10510 * 0.0_f32);
        t10515 = (t10513 + t10514);
        t10516 = !(t10515 > 9.999999747378752e-05_f32);
        if t10516 {
        } else {
        }
        t10541 = (t10334 - 0.0_f32);
        t10542 = (t10405 - 0.0_f32);
        t10543 = (t10336 - 0.0_f32);
        t10544 = (t10542 * 0.0_f32);
        t10545 = (t10541 * 0.0_f32);
        t10546 = (t10545 + t10544);
        t10547 = (t10543 * 0.0_f32);
        t10548 = (t10546 + t10547);
        t10549 = !(t10548 > 9.999999747378752e-05_f32);
        if t10549 {
        } else {
        }
        t10574 = (t10356 - 0.0_f32);
        t10575 = (t10406 - 0.0_f32);
        t10576 = (t10358 - 0.0_f32);
        t10577 = (t10575 * 0.0_f32);
        t10578 = (t10574 * 0.0_f32);
        t10579 = (t10578 + t10577);
        t10580 = (t10576 * 0.0_f32);
        t10581 = (t10579 + t10580);
        t10582 = !(t10581 > 9.999999747378752e-05_f32);
        if t10582 {
        } else {
        }
        t10607 = (t10377 - 0.0_f32);
        t10608 = (t10407 - 0.0_f32);
        t10609 = (t10379 - 0.0_f32);
        t10610 = (t10608 * 0.0_f32);
        t10611 = (t10607 * 0.0_f32);
        t10612 = (t10611 + t10610);
        t10613 = (t10609 * 0.0_f32);
        t10614 = (t10612 + t10613);
        t10615 = !(t10614 > 9.999999747378752e-05_f32);
        if t10615 {
        } else {
        }
        t10640 = (t10402 - 0.0_f32);
        t10641 = (t10408 - 0.0_f32);
        t10642 = (t10404 - 0.0_f32);
        t10643 = (t10641 * 0.0_f32);
        t10644 = (t10640 * 0.0_f32);
        t10645 = (t10644 + t10643);
        t10646 = (t10642 * 0.0_f32);
        t10647 = (t10645 + t10646);
        t10648 = !(t10647 > 9.999999747378752e-05_f32);
        if t10648 {
        } else {
        }
        out.push(Primitive {
            kind,
            shape: "triangle".into(),
            color: 156,
            points: vec![
                [t10409, t10410, t10411],
                [t10442, t10443, t10444],
                [t10475, t10476, t10477],
            ],
        });
        out.push(Primitive {
            kind,
            shape: "triangle".into(),
            color: 156,
            points: vec![
                [t10442, t10443, t10444],
                [t10475, t10476, t10477],
                [t10508, t10509, t10510],
            ],
        });
        out.push(Primitive {
            kind,
            shape: "triangle".into(),
            color: 156,
            points: vec![
                [t10442, t10443, t10444],
                [t10409, t10410, t10411],
                [t10475, t10476, t10477],
            ],
        });
        out.push(Primitive {
            kind,
            shape: "triangle".into(),
            color: 156,
            points: vec![
                [t10475, t10476, t10477],
                [t10442, t10443, t10444],
                [t10508, t10509, t10510],
            ],
        });
        t10673 = (t10314 - 0.20000000298023224_f32);
        t10314 = t10673;
        t10315 = t10328;
    }
}

pub fn kind_20(
    kind: u8,
    terrain: &Terrain,
    origin: V3,
    axis: V3,
    water: f32,
    rng: &mut RandomState,
    out: &mut Vec<Primitive>,
) {
    let mut t10674: f32 = 0.0;
    let mut t10675: f32 = 0.0;
    let mut t10676: f32 = 0.0;
    let mut t10677: f32 = 0.0;
    let mut t10678: f32 = 0.0;
    let mut t10679: f32 = 0.0;
    let mut t10680: f32 = 0.0;
    let mut t10681: f32 = 0.0;
    let mut t10682: f32 = 0.0;
    let mut t10683: f32 = 0.0;
    let mut t10684: f32 = 0.0;
    let mut t10685: f32 = 0.0;
    let mut t10686: f32 = 0.0;
    let mut t10687: f32 = 0.0;
    let mut t10688: f32 = 0.0;
    let mut t10689: f32 = 0.0;
    let mut t10690: f32 = 0.0;
    let mut t10691: f32 = 0.0;
    let mut t10692: f32 = 0.0;
    let mut t10693: f32 = 0.0;
    let mut t10694: f32 = 0.0;
    let mut t10695: f32 = 0.0;
    let mut t10696: f32 = 0.0;
    let mut t10697: f32 = 0.0;
    let mut t10698: f32 = 0.0;
    let mut t10699: f32 = 0.0;
    let mut t10700: f32 = 0.0;
    let mut t10701: f32 = 0.0;
    let mut t10702: f32 = 0.0;
    let mut t10703: f32 = 0.0;
    let mut t10704: f32 = 0.0;
    let mut t10705: f32 = 0.0;
    let mut t10706: f32 = 0.0;
    let mut t10707: f32 = 0.0;
    let mut t10708: f32 = 0.0;
    let mut t10709: f32 = 0.0;
    let mut t10710: f32 = 0.0;
    let mut t10711: f32 = 0.0;
    let mut t10712: f32 = 0.0;
    let mut t10713: f32 = 0.0;
    let mut t10714: f32 = 0.0;
    let mut t10715: f32 = 0.0;
    let mut t10716: f32 = 0.0;
    let mut t10717: f32 = 0.0;
    let mut t10718: f32 = 0.0;
    let mut t10719: f32 = 0.0;
    let mut t10720: f32 = 0.0;
    let mut t10721: f32 = 0.0;
    let mut t10722: f32 = 0.0;
    let mut t10723: f32 = 0.0;
    let mut t10724: f32 = 0.0;
    let mut t10725: f32 = 0.0;
    let mut t10726: f32 = 0.0;
    let mut t10727: f32 = 0.0;
    let mut t10728: f32 = 0.0;
    let mut t10729: f32 = 0.0;
    let mut t10730: f32 = 0.0;
    let mut t10731: f32 = 0.0;
    let mut t10732: f32 = 0.0;
    let mut t10733: f32 = 0.0;
    let mut t10734: f32 = 0.0;
    let mut t10735: f32 = 0.0;
    let mut t10736: f32 = 0.0;
    let mut t10737: f32 = 0.0;
    let mut t10738: f32 = 0.0;
    let mut t10739: f32 = 0.0;
    let mut t10740: f32 = 0.0;
    let mut t10741: f32 = 0.0;
    let mut t10742: f32 = 0.0;
    let mut t10743: f32 = 0.0;
    let mut t10744: f32 = 0.0;
    let mut t10745: f32 = 0.0;
    let mut t10746: f32 = 0.0;
    let mut t10747: f32 = 0.0;
    let mut t10748: f32 = 0.0;
    let mut t10749: f32 = 0.0;
    let mut t10750: f32 = 0.0;
    let mut t10751: f32 = 0.0;
    let mut t10752: f32 = 0.0;
    let mut t10753: f32 = 0.0;
    let mut t10754: f32 = 0.0;
    let mut t10755: f32 = 0.0;
    let mut t10756: f32 = 0.0;
    let mut t10757: f32 = 0.0;
    let mut t10758: f32 = 0.0;
    let mut t10759: f32 = 0.0;
    let mut t10760: f32 = 0.0;
    let mut t10761: f32 = 0.0;
    let mut t10762: f32 = 0.0;
    let mut t10763: f32 = 0.0;
    let mut t10764: f32 = 0.0;
    let mut t10765: f32 = 0.0;
    let mut t10766: f32 = 0.0;
    let mut t10767: f32 = 0.0;
    let mut t10768: f32 = 0.0;
    let mut t10769: f32 = 0.0;
    let mut t10770: f32 = 0.0;
    let mut t10771: f32 = 0.0;
    let mut t10772: f32 = 0.0;
    let mut t10773: f32 = 0.0;
    let mut t10774: f32 = 0.0;
    let mut t10775: f32 = 0.0;
    let mut t10776: f32 = 0.0;
    let mut t10777: f32 = 0.0;
    let mut t10778: f32 = 0.0;
    let mut t10779: f32 = 0.0;
    let mut t10780: f32 = 0.0;
    let mut t10781: f32 = 0.0;
    let mut t10782: f32 = 0.0;
    let mut t10783: f32 = 0.0;
    let mut t10784: f32 = 0.0;
    let mut t10785: f32 = 0.0;
    let mut t10786: f32 = 0.0;
    let mut t10787: f32 = 0.0;
    let mut t10788: f32 = 0.0;
    let mut t10789: f32 = 0.0;
    let mut t10790: f32 = 0.0;
    let mut t10791: f32 = 0.0;
    let mut t10792: f32 = 0.0;
    let mut t10793: f32 = 0.0;
    let mut t10794: f32 = 0.0;
    let mut t10795: f32 = 0.0;
    let mut t10796: f32 = 0.0;
    let mut t10797: f32 = 0.0;
    let mut t10798: f32 = 0.0;
    let mut t10799: f32 = 0.0;
    let mut t10800: f32 = 0.0;
    let mut t10801: f32 = 0.0;
    let mut t10802: f32 = 0.0;
    let mut t10803: f32 = 0.0;
    let mut t10804: f32 = 0.0;
    let mut t10805: f32 = 0.0;
    let mut t10806: f32 = 0.0;
    let mut t10807: f32 = 0.0;
    let mut t10808: f32 = 0.0;
    let mut t10809: f32 = 0.0;
    let mut t10810: f32 = 0.0;
    let mut t10811: f32 = 0.0;
    let mut t10812: f32 = 0.0;
    let mut t10813: f32 = 0.0;
    let mut t10814: f32 = 0.0;
    let mut t10815: f32 = 0.0;
    let mut t10816: f32 = 0.0;
    let mut t10817: f32 = 0.0;
    let mut t10818: f32 = 0.0;
    let mut t10819: f32 = 0.0;
    let mut t10820: f32 = 0.0;
    let mut t10821: f32 = 0.0;
    let mut t10822: f32 = 0.0;
    let mut t10823: f32 = 0.0;
    let mut t10824: f32 = 0.0;
    let mut t10825: f32 = 0.0;
    let mut t10826: f32 = 0.0;
    let mut t10827: bool = false;
    let mut t10852: f32 = 0.0;
    let mut t10853: f32 = 0.0;
    let mut t10854: f32 = 0.0;
    let mut t10855: f32 = 0.0;
    let mut t10856: f32 = 0.0;
    let mut t10857: f32 = 0.0;
    let mut t10858: f32 = 0.0;
    let mut t10859: f32 = 0.0;
    let mut t10860: bool = false;
    let mut t10885: f32 = 0.0;
    let mut t10886: f32 = 0.0;
    let mut t10887: f32 = 0.0;
    let mut t10888: f32 = 0.0;
    let mut t10889: f32 = 0.0;
    let mut t10890: f32 = 0.0;
    let mut t10891: f32 = 0.0;
    let mut t10892: f32 = 0.0;
    let mut t10893: bool = false;
    let mut t10918: f32 = 0.0;
    let mut t10919: f32 = 0.0;
    let mut t10920: f32 = 0.0;
    let mut t10921: f32 = 0.0;
    let mut t10922: f32 = 0.0;
    let mut t10923: f32 = 0.0;
    let mut t10924: f32 = 0.0;
    let mut t10925: f32 = 0.0;
    let mut t10926: bool = false;
    let mut t10951: f32 = 0.0;
    let mut t10952: f32 = 0.0;
    let mut t10953: f32 = 0.0;
    let mut t10954: f32 = 0.0;
    let mut t10955: f32 = 0.0;
    let mut t10956: f32 = 0.0;
    let mut t10957: f32 = 0.0;
    let mut t10958: f32 = 0.0;
    let mut t10959: bool = false;
    let mut t10984: f32 = 0.0;
    let mut t10985: f32 = 0.0;
    let mut t10986: f32 = 0.0;
    let mut t10987: f32 = 0.0;
    let mut t10988: f32 = 0.0;
    let mut t10989: f32 = 0.0;
    let mut t10990: f32 = 0.0;
    let mut t10991: f32 = 0.0;
    let mut t10992: bool = false;
    let mut t11017: f32 = 0.0;
    let mut t11018: f32 = 0.0;
    let mut t11019: f32 = 0.0;
    let mut t11020: f32 = 0.0;
    let mut t11021: f32 = 0.0;
    let mut t11022: f32 = 0.0;
    let mut t11023: f32 = 0.0;
    let mut t11024: f32 = 0.0;
    let mut t11025: bool = false;
    let mut t11050: f32 = 0.0;
    let mut t11051: f32 = 0.0;
    let mut t11052: f32 = 0.0;
    let mut t11053: f32 = 0.0;
    let mut t11054: f32 = 0.0;
    let mut t11055: f32 = 0.0;
    let mut t11056: f32 = 0.0;
    let mut t11057: f32 = 0.0;
    let mut t11058: bool = false;
    t10674 = terrain.height(origin[0], origin[2]);
    t10675 = (axis[0] * 1.0_f32);
    t10676 = (axis[1] * 0.0_f32);
    t10677 = (0.0_f32 * axis[0]);
    t10678 = (0.0_f32 * axis[1]);
    t10679 = (t10676 - t10675);
    t10680 = (axis[2] * 1.0_f32);
    t10681 = (axis[2] * 0.0_f32);
    t10682 = (t10680 - t10678);
    t10683 = (t10677 - t10681);
    t10684 = (t10682 * t10682);
    t10685 = (t10683 * t10683);
    t10686 = (t10685 + t10684);
    t10687 = (t10679 * t10679);
    t10688 = (t10686 + t10687);
    t10689 = sqrt(t10688);
    t10690 = (t10689 + 0.0010000000474974513_f32);
    t10691 = (t10682 / t10690);
    t10692 = (t10683 / t10690);
    t10693 = (t10679 / t10690);
    t10694 = (t10692 * axis[0]);
    t10695 = (t10691 * axis[1]);
    t10696 = (t10691 * axis[2]);
    t10697 = (t10692 * axis[2]);
    t10698 = (t10694 - t10695);
    t10699 = (t10693 * axis[1]);
    t10700 = (t10693 * axis[0]);
    t10701 = (t10699 - t10697);
    t10702 = (t10696 - t10700);
    t10703 = (axis[0] * 0.30000001192092896_f32);
    t10704 = (axis[1] * 0.30000001192092896_f32);
    t10705 = (axis[2] * 0.30000001192092896_f32);
    t10706 = (t10701 * 8.0_f32);
    t10707 = (t10702 * 8.0_f32);
    t10708 = (t10698 * 8.0_f32);
    t10709 = (t10691 * 0.30000001192092896_f32);
    t10710 = (t10692 * 0.30000001192092896_f32);
    t10711 = (t10693 * 0.30000001192092896_f32);
    t10712 = (t10701 * 7.0_f32);
    t10713 = (t10702 * 7.0_f32);
    t10714 = (t10698 * 7.0_f32);
    t10715 = (t10712 + origin[0]);
    t10716 = (t10713 + t10674);
    t10717 = (t10714 + origin[2]);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 164,
        points: vec![
            [t10715, t10716, t10717],
            [t10709, t10710, t10711],
            [t10706, t10707, t10708],
            [t10703, t10704, t10705],
        ],
    });
    t10718 = 18.0_f32;
    t10719 = -6.0_f32;
    while (t10718 > 6.0_f32) {
        t10720 = (t10701 * t10718);
        t10721 = (t10702 * t10718);
        t10722 = (t10698 * t10718);
        t10723 = (t10720 + origin[0]);
        t10724 = (t10721 + t10674);
        t10725 = (t10722 + origin[2]);
        t10726 = rng.table[usize::from(rng.cursor.wrapping_add(0))];
        t10727 = (t10726 * 6.283199787139893_f32);
        t10728 = cos(t10727);
        t10729 = rng.table[usize::from(rng.cursor.wrapping_add(0))];
        t10730 = (t10729 * 6.283199787139893_f32);
        t10731 = sin(t10730);
        t10732 = (t10719 * t10719);
        rng.cursor = rng.cursor.wrapping_add(2);
        t10733 = (t10732 / 60.0_f32);
        t10734 = rng.table[usize::from(rng.cursor.wrapping_add(0))];
        t10735 = (t10734 * 2.0_f32);
        t10736 = (t10734 * 0.30000001192092896_f32);
        t10737 = (t10736 + 0.6000000238418579_f32);
        t10738 = (t10737 - t10733);
        t10739 = (t10731 * t10738);
        t10740 = (t10738 * t10728);
        t10741 = (t10738 * 0.20000000298023224_f32);
        t10742 = (t10718 - t10741);
        t10743 = (12.0_f32 - t10742);
        t10744 = (t10743 - t10735);
        t10745 = (t10744 * 0.10000000149011612_f32);
        t10746 = (t10701 * t10745);
        t10747 = (t10702 * t10745);
        t10748 = (t10698 * t10745);
        t10749 = (t10739 * 3.5_f32);
        t10750 = (axis[0] * t10749);
        t10751 = (axis[1] * t10749);
        t10752 = (axis[2] * t10749);
        t10753 = (t10740 * 3.5_f32);
        t10754 = (t10691 * t10753);
        t10755 = (t10692 * t10753);
        t10756 = (t10693 * t10753);
        t10757 = (t10754 + t10723);
        t10758 = (t10755 + t10724);
        t10759 = (t10756 + t10725);
        t10760 = (t10750 + t10757);
        t10761 = (t10751 + t10758);
        t10762 = (t10752 + t10759);
        t10763 = (t10746 + t10760);
        t10764 = (t10747 + t10761);
        t10765 = (t10748 + t10762);
        t10766 = rng.table[usize::from(rng.cursor.wrapping_add(0))];
        t10767 = (t10766 * 2.0_f32);
        t10768 = (t10743 - t10767);
        t10769 = (t10768 * 0.10000000149011612_f32);
        t10770 = (t10701 * t10769);
        t10771 = (t10702 * t10769);
        t10772 = (t10698 * t10769);
        t10773 = (t10739 * 4.5_f32);
        t10774 = (axis[0] * t10773);
        t10775 = (axis[1] * t10773);
        t10776 = (axis[2] * t10773);
        t10777 = (t10740 * 4.5_f32);
        t10778 = (t10691 * t10777);
        t10779 = (t10692 * t10777);
        t10780 = (t10693 * t10777);
        t10781 = (t10778 + t10723);
        t10782 = (t10779 + t10724);
        t10783 = (t10780 + t10725);
        t10784 = (t10774 + t10781);
        t10785 = (t10775 + t10782);
        t10786 = (t10776 + t10783);
        t10787 = (t10770 + t10784);
        t10788 = (t10771 + t10785);
        t10789 = (t10772 + t10786);
        t10790 = rng.table[usize::from(rng.cursor.wrapping_add(0))];
        t10791 = (t10790 * 2.0_f32);
        t10792 = (1.0_f32 - t10791);
        t10793 = (t10792 * t10738);
        t10794 = (t10701 * t10793);
        t10795 = (t10702 * t10793);
        t10796 = (t10698 * t10793);
        t10797 = (axis[0] * t10740);
        t10798 = (axis[1] * t10740);
        t10799 = (axis[2] * t10740);
        t10800 = (t10691 * t10739);
        t10801 = (t10692 * t10739);
        t10802 = (t10693 * t10739);
        t10803 = (t10800 - t10797);
        t10804 = (t10801 - t10798);
        t10805 = (t10802 - t10799);
        t10806 = (t10794 + t10803);
        t10807 = (t10795 + t10804);
        t10808 = (t10796 + t10805);
        t10809 = (t10806 + t10763);
        t10810 = (t10807 + t10764);
        t10811 = (t10808 + t10765);
        t10812 = (t10763 - t10806);
        t10813 = (t10764 - t10807);
        t10814 = (t10765 - t10808);
        t10815 = terrain.height(t10723, t10725);
        t10816 = terrain.height(t10809, t10811);
        t10817 = terrain.height(t10812, t10814);
        t10818 = terrain.height(t10787, t10789);
        t10819 = (t10723 - 0.0_f32);
        t10820 = (t10724 - 0.0_f32);
        t10821 = (t10725 - 0.0_f32);
        t10822 = (t10820 * 0.0_f32);
        t10823 = (t10819 * 0.0_f32);
        t10824 = (t10823 + t10822);
        t10825 = (t10821 * 0.0_f32);
        t10826 = (t10824 + t10825);
        t10827 = !(t10826 > 9.999999747378752e-05_f32);
        if t10827 {
        } else {
        }
        t10852 = (t10809 - 0.0_f32);
        t10853 = (t10810 - 0.0_f32);
        t10854 = (t10811 - 0.0_f32);
        t10855 = (t10853 * 0.0_f32);
        t10856 = (t10852 * 0.0_f32);
        t10857 = (t10856 + t10855);
        t10858 = (t10854 * 0.0_f32);
        t10859 = (t10857 + t10858);
        t10860 = !(t10859 > 9.999999747378752e-05_f32);
        if t10860 {
        } else {
        }
        t10885 = (t10812 - 0.0_f32);
        t10886 = (t10813 - 0.0_f32);
        t10887 = (t10814 - 0.0_f32);
        t10888 = (t10886 * 0.0_f32);
        t10889 = (t10885 * 0.0_f32);
        t10890 = (t10889 + t10888);
        t10891 = (t10887 * 0.0_f32);
        t10892 = (t10890 + t10891);
        t10893 = !(t10892 > 9.999999747378752e-05_f32);
        if t10893 {
        } else {
        }
        t10918 = (t10787 - 0.0_f32);
        t10919 = (t10788 - 0.0_f32);
        t10920 = (t10789 - 0.0_f32);
        t10921 = (t10919 * 0.0_f32);
        t10922 = (t10918 * 0.0_f32);
        t10923 = (t10922 + t10921);
        t10924 = (t10920 * 0.0_f32);
        t10925 = (t10923 + t10924);
        t10926 = !(t10925 > 9.999999747378752e-05_f32);
        if t10926 {
        } else {
        }
        t10951 = (t10723 - 0.0_f32);
        t10952 = (t10815 - 0.0_f32);
        t10953 = (t10725 - 0.0_f32);
        t10954 = (t10952 * 0.0_f32);
        t10955 = (t10951 * 0.0_f32);
        t10956 = (t10955 + t10954);
        t10957 = (t10953 * 0.0_f32);
        t10958 = (t10956 + t10957);
        t10959 = !(t10958 > 9.999999747378752e-05_f32);
        if t10959 {
        } else {
        }
        t10984 = (t10809 - 0.0_f32);
        t10985 = (t10816 - 0.0_f32);
        t10986 = (t10811 - 0.0_f32);
        t10987 = (t10985 * 0.0_f32);
        t10988 = (t10984 * 0.0_f32);
        t10989 = (t10988 + t10987);
        t10990 = (t10986 * 0.0_f32);
        t10991 = (t10989 + t10990);
        t10992 = !(t10991 > 9.999999747378752e-05_f32);
        if t10992 {
        } else {
        }
        t11017 = (t10812 - 0.0_f32);
        t11018 = (t10817 - 0.0_f32);
        t11019 = (t10814 - 0.0_f32);
        t11020 = (t11018 * 0.0_f32);
        t11021 = (t11017 * 0.0_f32);
        t11022 = (t11021 + t11020);
        t11023 = (t11019 * 0.0_f32);
        t11024 = (t11022 + t11023);
        t11025 = !(t11024 > 9.999999747378752e-05_f32);
        if t11025 {
        } else {
        }
        t11050 = (t10787 - 0.0_f32);
        t11051 = (t10818 - 0.0_f32);
        t11052 = (t10789 - 0.0_f32);
        t11053 = (t11051 * 0.0_f32);
        t11054 = (t11050 * 0.0_f32);
        t11055 = (t11054 + t11053);
        t11056 = (t11052 * 0.0_f32);
        t11057 = (t11055 + t11056);
        t11058 = !(t11057 > 9.999999747378752e-05_f32);
        if t11058 {
        } else {
        }
        out.push(Primitive {
            kind,
            shape: "triangle".into(),
            color: 156,
            points: vec![
                [t10819, t10820, t10821],
                [t10852, t10853, t10854],
                [t10885, t10886, t10887],
            ],
        });
        out.push(Primitive {
            kind,
            shape: "triangle".into(),
            color: 156,
            points: vec![
                [t10852, t10853, t10854],
                [t10885, t10886, t10887],
                [t10918, t10919, t10920],
            ],
        });
        out.push(Primitive {
            kind,
            shape: "triangle".into(),
            color: 156,
            points: vec![
                [t10885, t10886, t10887],
                [t10852, t10853, t10854],
                [t10819, t10820, t10821],
            ],
        });
        out.push(Primitive {
            kind,
            shape: "triangle".into(),
            color: 156,
            points: vec![
                [t10918, t10919, t10920],
                [t10885, t10886, t10887],
                [t10852, t10853, t10854],
            ],
        });
        t10718 = t10742;
        t10719 = t10743;
    }
}

pub fn kind_21(
    kind: u8,
    terrain: &Terrain,
    origin: V3,
    axis: V3,
    water: f32,
    rng: &mut RandomState,
    out: &mut Vec<Primitive>,
) {
    let mut t11083: f32 = 0.0;
    let mut t11084: f32 = 0.0;
    let mut t11085: f32 = 0.0;
    let mut t11086: f32 = 0.0;
    let mut t11087: f32 = 0.0;
    let mut t11088: f32 = 0.0;
    let mut t11089: f32 = 0.0;
    let mut t11090: f32 = 0.0;
    let mut t11091: f32 = 0.0;
    let mut t11092: f32 = 0.0;
    let mut t11093: f32 = 0.0;
    let mut t11094: f32 = 0.0;
    let mut t11095: f32 = 0.0;
    let mut t11096: f32 = 0.0;
    let mut t11097: f32 = 0.0;
    let mut t11098: f32 = 0.0;
    let mut t11099: f32 = 0.0;
    let mut t11100: f32 = 0.0;
    let mut t11101: f32 = 0.0;
    let mut t11102: f32 = 0.0;
    let mut t11103: f32 = 0.0;
    let mut t11104: f32 = 0.0;
    let mut t11105: f32 = 0.0;
    let mut t11106: f32 = 0.0;
    let mut t11107: f32 = 0.0;
    let mut t11108: f32 = 0.0;
    let mut t11109: f32 = 0.0;
    let mut t11110: f32 = 0.0;
    let mut t11111: f32 = 0.0;
    let mut t11112: f32 = 0.0;
    let mut t11113: f32 = 0.0;
    let mut t11114: f32 = 0.0;
    let mut t11115: f32 = 0.0;
    let mut t11116: f32 = 0.0;
    let mut t11117: f32 = 0.0;
    let mut t11118: f32 = 0.0;
    let mut t11119: f32 = 0.0;
    let mut t11120: f32 = 0.0;
    let mut t11121: f32 = 0.0;
    let mut t11122: f32 = 0.0;
    let mut t11123: f32 = 0.0;
    let mut t11124: f32 = 0.0;
    let mut t11125: f32 = 0.0;
    let mut t11126: f32 = 0.0;
    let mut t11127: f32 = 0.0;
    let mut t11128: f32 = 0.0;
    let mut t11129: f32 = 0.0;
    let mut t11130: f32 = 0.0;
    let mut t11131: f32 = 0.0;
    let mut t11132: f32 = 0.0;
    let mut t11133: f32 = 0.0;
    let mut t11134: f32 = 0.0;
    let mut t11135: f32 = 0.0;
    let mut t11136: f32 = 0.0;
    let mut t11137: f32 = 0.0;
    let mut t11138: f32 = 0.0;
    let mut t11139: f32 = 0.0;
    let mut t11140: f32 = 0.0;
    let mut t11141: f32 = 0.0;
    let mut t11142: f32 = 0.0;
    let mut t11143: f32 = 0.0;
    let mut t11144: f32 = 0.0;
    let mut t11145: f32 = 0.0;
    let mut t11146: f32 = 0.0;
    let mut t11147: f32 = 0.0;
    let mut t11148: f32 = 0.0;
    let mut t11149: f32 = 0.0;
    let mut t11150: f32 = 0.0;
    let mut t11151: f32 = 0.0;
    let mut t11152: f32 = 0.0;
    let mut t11153: f32 = 0.0;
    let mut t11154: f32 = 0.0;
    let mut t11155: f32 = 0.0;
    let mut t11156: f32 = 0.0;
    let mut t11157: f32 = 0.0;
    let mut t11158: f32 = 0.0;
    let mut t11159: f32 = 0.0;
    let mut t11160: f32 = 0.0;
    let mut t11161: f32 = 0.0;
    let mut t11162: f32 = 0.0;
    let mut t11163: f32 = 0.0;
    let mut t11164: f32 = 0.0;
    let mut t11165: f32 = 0.0;
    let mut t11166: f32 = 0.0;
    let mut t11167: f32 = 0.0;
    let mut t11168: f32 = 0.0;
    let mut t11169: f32 = 0.0;
    let mut t11170: f32 = 0.0;
    let mut t11171: f32 = 0.0;
    let mut t11172: bool = false;
    let mut t11197: f32 = 0.0;
    let mut t11198: f32 = 0.0;
    let mut t11199: f32 = 0.0;
    let mut t11200: f32 = 0.0;
    let mut t11201: f32 = 0.0;
    let mut t11202: f32 = 0.0;
    let mut t11203: f32 = 0.0;
    let mut t11204: f32 = 0.0;
    let mut t11205: bool = false;
    let mut t11230: f32 = 0.0;
    let mut t11231: f32 = 0.0;
    let mut t11232: f32 = 0.0;
    let mut t11233: f32 = 0.0;
    let mut t11234: f32 = 0.0;
    let mut t11235: f32 = 0.0;
    let mut t11236: f32 = 0.0;
    let mut t11237: f32 = 0.0;
    let mut t11238: bool = false;
    let mut t11263: f32 = 0.0;
    let mut t11264: f32 = 0.0;
    let mut t11265: f32 = 0.0;
    let mut t11266: f32 = 0.0;
    let mut t11267: f32 = 0.0;
    let mut t11268: f32 = 0.0;
    let mut t11269: f32 = 0.0;
    let mut t11270: f32 = 0.0;
    let mut t11271: bool = false;
    let mut t11296: f32 = 0.0;
    let mut t11297: f32 = 0.0;
    let mut t11298: f32 = 0.0;
    let mut t11299: f32 = 0.0;
    let mut t11300: f32 = 0.0;
    let mut t11301: f32 = 0.0;
    let mut t11302: f32 = 0.0;
    let mut t11303: f32 = 0.0;
    let mut t11304: bool = false;
    let mut t11329: f32 = 0.0;
    let mut t11330: f32 = 0.0;
    let mut t11331: f32 = 0.0;
    let mut t11332: f32 = 0.0;
    let mut t11333: f32 = 0.0;
    let mut t11334: f32 = 0.0;
    let mut t11335: f32 = 0.0;
    let mut t11336: f32 = 0.0;
    let mut t11337: bool = false;
    let mut t11362: f32 = 0.0;
    let mut t11363: f32 = 0.0;
    let mut t11364: f32 = 0.0;
    let mut t11365: f32 = 0.0;
    let mut t11366: f32 = 0.0;
    let mut t11367: f32 = 0.0;
    let mut t11368: f32 = 0.0;
    let mut t11369: f32 = 0.0;
    let mut t11370: bool = false;
    let mut t11395: f32 = 0.0;
    let mut t11396: f32 = 0.0;
    let mut t11397: f32 = 0.0;
    let mut t11398: f32 = 0.0;
    let mut t11399: f32 = 0.0;
    let mut t11400: f32 = 0.0;
    let mut t11401: f32 = 0.0;
    let mut t11402: f32 = 0.0;
    let mut t11403: bool = false;
    let mut t11428: f32 = 0.0;
    let mut t11429: f32 = 0.0;
    let mut t11430: f32 = 0.0;
    let mut t11431: f32 = 0.0;
    let mut t11432: f32 = 0.0;
    let mut t11433: f32 = 0.0;
    let mut t11434: f32 = 0.0;
    let mut t11435: f32 = 0.0;
    let mut t11436: f32 = 0.0;
    let mut t11437: f32 = 0.0;
    let mut t11438: f32 = 0.0;
    let mut t11439: f32 = 0.0;
    let mut t11440: f32 = 0.0;
    let mut t11441: f32 = 0.0;
    let mut t11442: f32 = 0.0;
    let mut t11443: f32 = 0.0;
    let mut t11444: f32 = 0.0;
    let mut t11445: f32 = 0.0;
    let mut t11446: f32 = 0.0;
    let mut t11447: f32 = 0.0;
    let mut t11448: f32 = 0.0;
    let mut t11449: f32 = 0.0;
    let mut t11450: f32 = 0.0;
    let mut t11451: f32 = 0.0;
    let mut t11452: f32 = 0.0;
    let mut t11453: f32 = 0.0;
    let mut t11454: f32 = 0.0;
    let mut t11455: f32 = 0.0;
    let mut t11456: f32 = 0.0;
    let mut t11457: f32 = 0.0;
    let mut t11458: f32 = 0.0;
    let mut t11459: f32 = 0.0;
    let mut t11460: f32 = 0.0;
    let mut t11461: f32 = 0.0;
    let mut t11462: f32 = 0.0;
    let mut t11463: f32 = 0.0;
    let mut t11464: f32 = 0.0;
    let mut t11465: f32 = 0.0;
    let mut t11466: f32 = 0.0;
    let mut t11467: f32 = 0.0;
    let mut t11468: f32 = 0.0;
    let mut t11469: f32 = 0.0;
    let mut t11470: f32 = 0.0;
    let mut t11471: f32 = 0.0;
    let mut t11472: f32 = 0.0;
    let mut t11473: f32 = 0.0;
    let mut t11474: f32 = 0.0;
    let mut t11475: f32 = 0.0;
    let mut t11476: f32 = 0.0;
    let mut t11477: f32 = 0.0;
    let mut t11478: f32 = 0.0;
    let mut t11479: f32 = 0.0;
    let mut t11480: f32 = 0.0;
    let mut t11481: f32 = 0.0;
    let mut t11482: f32 = 0.0;
    let mut t11483: f32 = 0.0;
    let mut t11484: f32 = 0.0;
    let mut t11485: f32 = 0.0;
    let mut t11486: f32 = 0.0;
    let mut t11487: f32 = 0.0;
    let mut t11488: f32 = 0.0;
    let mut t11489: f32 = 0.0;
    let mut t11490: f32 = 0.0;
    let mut t11491: f32 = 0.0;
    let mut t11492: f32 = 0.0;
    let mut t11493: f32 = 0.0;
    let mut t11494: f32 = 0.0;
    let mut t11495: f32 = 0.0;
    let mut t11496: f32 = 0.0;
    let mut t11497: f32 = 0.0;
    let mut t11498: f32 = 0.0;
    let mut t11499: f32 = 0.0;
    let mut t11500: f32 = 0.0;
    let mut t11501: f32 = 0.0;
    let mut t11502: f32 = 0.0;
    let mut t11503: f32 = 0.0;
    let mut t11504: f32 = 0.0;
    let mut t11505: f32 = 0.0;
    let mut t11506: f32 = 0.0;
    let mut t11507: f32 = 0.0;
    let mut t11508: f32 = 0.0;
    let mut t11509: f32 = 0.0;
    let mut t11510: f32 = 0.0;
    let mut t11511: f32 = 0.0;
    let mut t11512: f32 = 0.0;
    let mut t11513: f32 = 0.0;
    let mut t11514: f32 = 0.0;
    let mut t11515: f32 = 0.0;
    let mut t11516: f32 = 0.0;
    let mut t11517: f32 = 0.0;
    let mut t11518: f32 = 0.0;
    let mut t11519: f32 = 0.0;
    let mut t11520: f32 = 0.0;
    let mut t11521: f32 = 0.0;
    let mut t11522: f32 = 0.0;
    let mut t11523: f32 = 0.0;
    let mut t11524: f32 = 0.0;
    let mut t11525: f32 = 0.0;
    let mut t11526: f32 = 0.0;
    t11083 = terrain.height(origin[0], origin[2]);
    t11084 = (axis[0] * 1.0_f32);
    t11085 = (axis[1] * 0.0_f32);
    t11086 = (0.0_f32 * axis[0]);
    t11087 = (0.0_f32 * axis[1]);
    t11088 = (t11085 - t11084);
    t11089 = (axis[2] * 1.0_f32);
    t11090 = (axis[2] * 0.0_f32);
    t11091 = (t11089 - t11087);
    t11092 = (t11086 - t11090);
    t11093 = (t11091 * t11091);
    t11094 = (t11092 * t11092);
    t11095 = (t11094 + t11093);
    t11096 = (t11088 * t11088);
    t11097 = (t11095 + t11096);
    t11098 = sqrt(t11097);
    t11099 = (t11098 + 0.0010000000474974513_f32);
    t11100 = (t11091 / t11099);
    t11101 = (t11092 / t11099);
    t11102 = (t11088 / t11099);
    t11103 = (t11101 * axis[0]);
    t11104 = (t11100 * axis[1]);
    t11105 = (t11100 * axis[2]);
    t11106 = (t11101 * axis[2]);
    t11107 = (t11103 - t11104);
    t11108 = (t11102 * axis[1]);
    t11109 = (t11102 * axis[0]);
    t11110 = (t11108 - t11106);
    t11111 = (t11105 - t11109);
    t11112 = (axis[0] * 1.7000000476837158_f32);
    t11113 = (axis[1] * 1.7000000476837158_f32);
    t11114 = (axis[2] * 1.7000000476837158_f32);
    t11115 = (t11100 * 0.30000001192092896_f32);
    t11116 = (t11101 * 0.30000001192092896_f32);
    t11117 = (t11102 * 0.30000001192092896_f32);
    t11118 = (t11115 + origin[0]);
    t11119 = (t11116 + t11083);
    t11120 = (t11117 + origin[2]);
    t11121 = (t11112 + t11118);
    t11122 = (t11113 + t11119);
    t11123 = (t11114 + t11120);
    t11124 = (axis[0] * 1.7000000476837158_f32);
    t11125 = (axis[1] * 1.7000000476837158_f32);
    t11126 = (axis[2] * 1.7000000476837158_f32);
    t11127 = (t11100 * 0.30000001192092896_f32);
    t11128 = (t11101 * 0.30000001192092896_f32);
    t11129 = (t11102 * 0.30000001192092896_f32);
    t11130 = (t11127 + origin[0]);
    t11131 = (t11128 + t11083);
    t11132 = (t11129 + origin[2]);
    t11133 = (t11130 - t11124);
    t11134 = (t11131 - t11125);
    t11135 = (t11132 - t11126);
    t11136 = (axis[0] * 1.7000000476837158_f32);
    t11137 = (axis[1] * 1.7000000476837158_f32);
    t11138 = (axis[2] * 1.7000000476837158_f32);
    t11139 = (t11100 * 0.30000001192092896_f32);
    t11140 = (t11101 * 0.30000001192092896_f32);
    t11141 = (t11102 * 0.30000001192092896_f32);
    t11142 = (origin[0] - t11139);
    t11143 = (t11083 - t11140);
    t11144 = (origin[2] - t11141);
    t11145 = (t11136 + t11142);
    t11146 = (t11137 + t11143);
    t11147 = (t11138 + t11144);
    t11148 = (axis[0] * 1.7000000476837158_f32);
    t11149 = (axis[1] * 1.7000000476837158_f32);
    t11150 = (axis[2] * 1.7000000476837158_f32);
    t11151 = (t11100 * 0.30000001192092896_f32);
    t11152 = (t11101 * 0.30000001192092896_f32);
    t11153 = (t11102 * 0.30000001192092896_f32);
    t11154 = (origin[0] - t11151);
    t11155 = (t11083 - t11152);
    t11156 = (origin[2] - t11153);
    t11157 = (t11154 - t11148);
    t11158 = (t11155 - t11149);
    t11159 = (t11156 - t11150);
    t11160 = terrain.height(t11121, t11123);
    t11161 = terrain.height(t11133, t11135);
    t11162 = terrain.height(t11145, t11147);
    t11163 = terrain.height(t11157, t11159);
    t11164 = (t11121 - 0.0_f32);
    t11165 = (t11122 - 0.0_f32);
    t11166 = (t11123 - 0.0_f32);
    t11167 = (t11165 * 0.0_f32);
    t11168 = (t11164 * 0.0_f32);
    t11169 = (t11168 + t11167);
    t11170 = (t11166 * 0.0_f32);
    t11171 = (t11169 + t11170);
    t11172 = !(t11171 > 9.999999747378752e-05_f32);
    if t11172 {
    } else {
    }
    t11197 = (t11133 - 0.0_f32);
    t11198 = (t11134 - 0.0_f32);
    t11199 = (t11135 - 0.0_f32);
    t11200 = (t11198 * 0.0_f32);
    t11201 = (t11197 * 0.0_f32);
    t11202 = (t11201 + t11200);
    t11203 = (t11199 * 0.0_f32);
    t11204 = (t11202 + t11203);
    t11205 = !(t11204 > 9.999999747378752e-05_f32);
    if t11205 {
    } else {
    }
    t11230 = (t11145 - 0.0_f32);
    t11231 = (t11146 - 0.0_f32);
    t11232 = (t11147 - 0.0_f32);
    t11233 = (t11231 * 0.0_f32);
    t11234 = (t11230 * 0.0_f32);
    t11235 = (t11234 + t11233);
    t11236 = (t11232 * 0.0_f32);
    t11237 = (t11235 + t11236);
    t11238 = !(t11237 > 9.999999747378752e-05_f32);
    if t11238 {
    } else {
    }
    t11263 = (t11157 - 0.0_f32);
    t11264 = (t11158 - 0.0_f32);
    t11265 = (t11159 - 0.0_f32);
    t11266 = (t11264 * 0.0_f32);
    t11267 = (t11263 * 0.0_f32);
    t11268 = (t11267 + t11266);
    t11269 = (t11265 * 0.0_f32);
    t11270 = (t11268 + t11269);
    t11271 = !(t11270 > 9.999999747378752e-05_f32);
    if t11271 {
    } else {
    }
    t11296 = (t11121 - 0.0_f32);
    t11297 = (t11160 - 0.0_f32);
    t11298 = (t11123 - 0.0_f32);
    t11299 = (t11297 * 0.0_f32);
    t11300 = (t11296 * 0.0_f32);
    t11301 = (t11300 + t11299);
    t11302 = (t11298 * 0.0_f32);
    t11303 = (t11301 + t11302);
    t11304 = !(t11303 > 9.999999747378752e-05_f32);
    if t11304 {
    } else {
    }
    t11329 = (t11133 - 0.0_f32);
    t11330 = (t11161 - 0.0_f32);
    t11331 = (t11135 - 0.0_f32);
    t11332 = (t11330 * 0.0_f32);
    t11333 = (t11329 * 0.0_f32);
    t11334 = (t11333 + t11332);
    t11335 = (t11331 * 0.0_f32);
    t11336 = (t11334 + t11335);
    t11337 = !(t11336 > 9.999999747378752e-05_f32);
    if t11337 {
    } else {
    }
    t11362 = (t11145 - 0.0_f32);
    t11363 = (t11162 - 0.0_f32);
    t11364 = (t11147 - 0.0_f32);
    t11365 = (t11363 * 0.0_f32);
    t11366 = (t11362 * 0.0_f32);
    t11367 = (t11366 + t11365);
    t11368 = (t11364 * 0.0_f32);
    t11369 = (t11367 + t11368);
    t11370 = !(t11369 > 9.999999747378752e-05_f32);
    if t11370 {
    } else {
    }
    t11395 = (t11157 - 0.0_f32);
    t11396 = (t11163 - 0.0_f32);
    t11397 = (t11159 - 0.0_f32);
    t11398 = (t11396 * 0.0_f32);
    t11399 = (t11395 * 0.0_f32);
    t11400 = (t11399 + t11398);
    t11401 = (t11397 * 0.0_f32);
    t11402 = (t11400 + t11401);
    t11403 = !(t11402 > 9.999999747378752e-05_f32);
    if t11403 {
    } else {
    }
    t11428 = (axis[0] * 0.30000001192092896_f32);
    t11429 = (axis[1] * 0.30000001192092896_f32);
    t11430 = (axis[2] * 0.30000001192092896_f32);
    t11431 = (t11110 * 4.0_f32);
    t11432 = (t11111 * 4.0_f32);
    t11433 = (t11107 * 4.0_f32);
    t11434 = (t11100 * 0.30000001192092896_f32);
    t11435 = (t11101 * 0.30000001192092896_f32);
    t11436 = (t11102 * 0.30000001192092896_f32);
    t11437 = (t11110 * 3.0_f32);
    t11438 = (t11111 * 3.0_f32);
    t11439 = (t11107 * 3.0_f32);
    t11440 = (t11437 + origin[0]);
    t11441 = (t11438 + t11083);
    t11442 = (t11439 + origin[2]);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 156,
        points: vec![
            [t11440, t11441, t11442],
            [t11434, t11435, t11436],
            [t11431, t11432, t11433],
            [t11428, t11429, t11430],
        ],
    });
    t11443 = (axis[0] * 0.699999988079071_f32);
    t11444 = (axis[1] * 0.699999988079071_f32);
    t11445 = (axis[2] * 0.699999988079071_f32);
    t11446 = (t11110 * 0.30000001192092896_f32);
    t11447 = (t11111 * 0.30000001192092896_f32);
    t11448 = (t11107 * 0.30000001192092896_f32);
    t11449 = (t11100 * 0.30000001192092896_f32);
    t11450 = (t11101 * 0.30000001192092896_f32);
    t11451 = (t11102 * 0.30000001192092896_f32);
    t11452 = (axis[0] * 1.0_f32);
    t11453 = (axis[1] * 1.0_f32);
    t11454 = (axis[2] * 1.0_f32);
    t11455 = (t11110 * 3.5_f32);
    t11456 = (t11111 * 3.5_f32);
    t11457 = (t11107 * 3.5_f32);
    t11458 = (t11455 + origin[0]);
    t11459 = (t11456 + t11083);
    t11460 = (t11457 + origin[2]);
    t11461 = (t11452 + t11458);
    t11462 = (t11453 + t11459);
    t11463 = (t11454 + t11460);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 156,
        points: vec![
            [t11461, t11462, t11463],
            [t11449, t11450, t11451],
            [t11446, t11447, t11448],
            [t11443, t11444, t11445],
        ],
    });
    t11464 = (axis[0] * 0.699999988079071_f32);
    t11465 = (axis[1] * 0.699999988079071_f32);
    t11466 = (axis[2] * 0.699999988079071_f32);
    t11467 = (t11110 * 0.30000001192092896_f32);
    t11468 = (t11111 * 0.30000001192092896_f32);
    t11469 = (t11107 * 0.30000001192092896_f32);
    t11470 = (t11100 * 0.30000001192092896_f32);
    t11471 = (t11101 * 0.30000001192092896_f32);
    t11472 = (t11102 * 0.30000001192092896_f32);
    t11473 = (axis[0] * 1.0_f32);
    t11474 = (axis[1] * 1.0_f32);
    t11475 = (axis[2] * 1.0_f32);
    t11476 = (t11110 * 2.5_f32);
    t11477 = (t11111 * 2.5_f32);
    t11478 = (t11107 * 2.5_f32);
    t11479 = (t11476 + origin[0]);
    t11480 = (t11477 + t11083);
    t11481 = (t11478 + origin[2]);
    t11482 = (t11479 - t11473);
    t11483 = (t11480 - t11474);
    t11484 = (t11481 - t11475);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 156,
        points: vec![
            [t11482, t11483, t11484],
            [t11470, t11471, t11472],
            [t11467, t11468, t11469],
            [t11464, t11465, t11466],
        ],
    });
    t11485 = (axis[0] * 0.30000001192092896_f32);
    t11486 = (axis[1] * 0.30000001192092896_f32);
    t11487 = (axis[2] * 0.30000001192092896_f32);
    t11488 = (t11110 * 1.0_f32);
    t11489 = (t11111 * 1.0_f32);
    t11490 = (t11107 * 1.0_f32);
    t11491 = (t11100 * 0.30000001192092896_f32);
    t11492 = (t11101 * 0.30000001192092896_f32);
    t11493 = (t11102 * 0.30000001192092896_f32);
    t11494 = (axis[0] * 1.399999976158142_f32);
    t11495 = (axis[1] * 1.399999976158142_f32);
    t11496 = (axis[2] * 1.399999976158142_f32);
    t11497 = (t11110 * 4.5_f32);
    t11498 = (t11111 * 4.5_f32);
    t11499 = (t11107 * 4.5_f32);
    t11500 = (t11497 + origin[0]);
    t11501 = (t11498 + t11083);
    t11502 = (t11499 + origin[2]);
    t11503 = (t11494 + t11500);
    t11504 = (t11495 + t11501);
    t11505 = (t11496 + t11502);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 156,
        points: vec![
            [t11503, t11504, t11505],
            [t11491, t11492, t11493],
            [t11488, t11489, t11490],
            [t11485, t11486, t11487],
        ],
    });
    t11506 = (axis[0] * 0.30000001192092896_f32);
    t11507 = (axis[1] * 0.30000001192092896_f32);
    t11508 = (axis[2] * 0.30000001192092896_f32);
    t11509 = (t11110 * 1.0_f32);
    t11510 = (t11111 * 1.0_f32);
    t11511 = (t11107 * 1.0_f32);
    t11512 = (t11100 * 0.30000001192092896_f32);
    t11513 = (t11101 * 0.30000001192092896_f32);
    t11514 = (t11102 * 0.30000001192092896_f32);
    t11515 = (axis[0] * 1.399999976158142_f32);
    t11516 = (axis[1] * 1.399999976158142_f32);
    t11517 = (axis[2] * 1.399999976158142_f32);
    t11518 = (t11110 * 3.5_f32);
    t11519 = (t11111 * 3.5_f32);
    t11520 = (t11107 * 3.5_f32);
    t11521 = (t11518 + origin[0]);
    t11522 = (t11519 + t11083);
    t11523 = (t11520 + origin[2]);
    t11524 = (t11521 - t11515);
    t11525 = (t11522 - t11516);
    t11526 = (t11523 - t11517);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 156,
        points: vec![
            [t11524, t11525, t11526],
            [t11512, t11513, t11514],
            [t11509, t11510, t11511],
            [t11506, t11507, t11508],
        ],
    });
}

pub fn kind_22(
    kind: u8,
    terrain: &Terrain,
    origin: V3,
    axis: V3,
    water: f32,
    rng: &mut RandomState,
    out: &mut Vec<Primitive>,
) {
    let mut t11527: f32 = 0.0;
    let mut t11528: f32 = 0.0;
    let mut t11529: f32 = 0.0;
    let mut t11530: f32 = 0.0;
    let mut t11531: f32 = 0.0;
    let mut t11532: f32 = 0.0;
    let mut t11533: f32 = 0.0;
    let mut t11534: f32 = 0.0;
    let mut t11535: f32 = 0.0;
    let mut t11536: f32 = 0.0;
    let mut t11537: f32 = 0.0;
    let mut t11538: f32 = 0.0;
    let mut t11539: f32 = 0.0;
    let mut t11540: f32 = 0.0;
    let mut t11541: f32 = 0.0;
    let mut t11542: f32 = 0.0;
    let mut t11543: f32 = 0.0;
    let mut t11544: f32 = 0.0;
    let mut t11545: f32 = 0.0;
    let mut t11546: f32 = 0.0;
    let mut t11547: f32 = 0.0;
    let mut t11548: f32 = 0.0;
    let mut t11549: f32 = 0.0;
    let mut t11550: f32 = 0.0;
    let mut t11551: f32 = 0.0;
    let mut t11552: f32 = 0.0;
    let mut t11553: f32 = 0.0;
    let mut t11554: f32 = 0.0;
    let mut t11555: f32 = 0.0;
    let mut t11556: f32 = 0.0;
    let mut t11557: f32 = 0.0;
    let mut t11558: f32 = 0.0;
    let mut t11559: f32 = 0.0;
    let mut t11560: f32 = 0.0;
    let mut t11561: f32 = 0.0;
    let mut t11562: f32 = 0.0;
    let mut t11563: f32 = 0.0;
    let mut t11564: f32 = 0.0;
    let mut t11565: f32 = 0.0;
    let mut t11566: f32 = 0.0;
    let mut t11567: f32 = 0.0;
    let mut t11568: f32 = 0.0;
    let mut t11569: f32 = 0.0;
    let mut t11570: f32 = 0.0;
    let mut t11571: f32 = 0.0;
    let mut t11572: f32 = 0.0;
    let mut t11573: f32 = 0.0;
    let mut t11574: f32 = 0.0;
    let mut t11575: f32 = 0.0;
    let mut t11576: f32 = 0.0;
    let mut t11577: f32 = 0.0;
    let mut t11578: f32 = 0.0;
    let mut t11579: f32 = 0.0;
    let mut t11580: f32 = 0.0;
    let mut t11581: f32 = 0.0;
    let mut t11582: f32 = 0.0;
    let mut t11583: f32 = 0.0;
    let mut t11584: f32 = 0.0;
    let mut t11585: f32 = 0.0;
    let mut t11586: f32 = 0.0;
    let mut t11587: f32 = 0.0;
    let mut t11588: f32 = 0.0;
    let mut t11589: f32 = 0.0;
    let mut t11590: f32 = 0.0;
    let mut t11591: f32 = 0.0;
    let mut t11592: f32 = 0.0;
    let mut t11593: f32 = 0.0;
    let mut t11594: f32 = 0.0;
    let mut t11595: f32 = 0.0;
    let mut t11596: f32 = 0.0;
    let mut t11597: f32 = 0.0;
    let mut t11598: f32 = 0.0;
    let mut t11599: f32 = 0.0;
    let mut t11600: f32 = 0.0;
    let mut t11601: f32 = 0.0;
    let mut t11602: f32 = 0.0;
    let mut t11603: f32 = 0.0;
    let mut t11604: f32 = 0.0;
    let mut t11605: f32 = 0.0;
    let mut t11606: f32 = 0.0;
    let mut t11607: f32 = 0.0;
    let mut t11608: f32 = 0.0;
    let mut t11609: f32 = 0.0;
    let mut t11610: f32 = 0.0;
    let mut t11611: f32 = 0.0;
    let mut t11612: f32 = 0.0;
    let mut t11613: f32 = 0.0;
    let mut t11614: f32 = 0.0;
    let mut t11615: f32 = 0.0;
    let mut t11616: bool = false;
    let mut t11641: f32 = 0.0;
    let mut t11642: f32 = 0.0;
    let mut t11643: f32 = 0.0;
    let mut t11644: f32 = 0.0;
    let mut t11645: f32 = 0.0;
    let mut t11646: f32 = 0.0;
    let mut t11647: f32 = 0.0;
    let mut t11648: f32 = 0.0;
    let mut t11649: bool = false;
    let mut t11674: f32 = 0.0;
    let mut t11675: f32 = 0.0;
    let mut t11676: f32 = 0.0;
    let mut t11677: f32 = 0.0;
    let mut t11678: f32 = 0.0;
    let mut t11679: f32 = 0.0;
    let mut t11680: f32 = 0.0;
    let mut t11681: f32 = 0.0;
    let mut t11682: bool = false;
    let mut t11707: f32 = 0.0;
    let mut t11708: f32 = 0.0;
    let mut t11709: f32 = 0.0;
    let mut t11710: f32 = 0.0;
    let mut t11711: f32 = 0.0;
    let mut t11712: f32 = 0.0;
    let mut t11713: f32 = 0.0;
    let mut t11714: f32 = 0.0;
    let mut t11715: bool = false;
    let mut t11740: f32 = 0.0;
    let mut t11741: f32 = 0.0;
    let mut t11742: f32 = 0.0;
    let mut t11743: f32 = 0.0;
    let mut t11744: f32 = 0.0;
    let mut t11745: f32 = 0.0;
    let mut t11746: f32 = 0.0;
    let mut t11747: f32 = 0.0;
    let mut t11748: bool = false;
    let mut t11773: f32 = 0.0;
    let mut t11774: f32 = 0.0;
    let mut t11775: f32 = 0.0;
    let mut t11776: f32 = 0.0;
    let mut t11777: f32 = 0.0;
    let mut t11778: f32 = 0.0;
    let mut t11779: f32 = 0.0;
    let mut t11780: f32 = 0.0;
    let mut t11781: bool = false;
    let mut t11806: f32 = 0.0;
    let mut t11807: f32 = 0.0;
    let mut t11808: f32 = 0.0;
    let mut t11809: f32 = 0.0;
    let mut t11810: f32 = 0.0;
    let mut t11811: f32 = 0.0;
    let mut t11812: f32 = 0.0;
    let mut t11813: f32 = 0.0;
    let mut t11814: bool = false;
    let mut t11839: f32 = 0.0;
    let mut t11840: f32 = 0.0;
    let mut t11841: f32 = 0.0;
    let mut t11842: f32 = 0.0;
    let mut t11843: f32 = 0.0;
    let mut t11844: f32 = 0.0;
    let mut t11845: f32 = 0.0;
    let mut t11846: f32 = 0.0;
    let mut t11847: bool = false;
    let mut t11872: f32 = 0.0;
    let mut t11873: f32 = 0.0;
    let mut t11874: f32 = 0.0;
    let mut t11875: f32 = 0.0;
    let mut t11876: f32 = 0.0;
    let mut t11877: f32 = 0.0;
    let mut t11878: f32 = 0.0;
    let mut t11879: f32 = 0.0;
    let mut t11880: f32 = 0.0;
    let mut t11881: f32 = 0.0;
    let mut t11882: f32 = 0.0;
    let mut t11883: f32 = 0.0;
    let mut t11884: f32 = 0.0;
    let mut t11885: f32 = 0.0;
    let mut t11886: f32 = 0.0;
    let mut t11887: f32 = 0.0;
    let mut t11888: f32 = 0.0;
    let mut t11889: f32 = 0.0;
    let mut t11890: f32 = 0.0;
    let mut t11891: f32 = 0.0;
    let mut t11892: f32 = 0.0;
    let mut t11893: f32 = 0.0;
    let mut t11894: f32 = 0.0;
    let mut t11895: f32 = 0.0;
    let mut t11896: f32 = 0.0;
    let mut t11897: f32 = 0.0;
    let mut t11898: f32 = 0.0;
    let mut t11899: f32 = 0.0;
    let mut t11900: f32 = 0.0;
    let mut t11901: f32 = 0.0;
    let mut t11902: f32 = 0.0;
    let mut t11903: f32 = 0.0;
    let mut t11904: f32 = 0.0;
    let mut t11905: f32 = 0.0;
    let mut t11906: f32 = 0.0;
    let mut t11907: f32 = 0.0;
    let mut t11908: f32 = 0.0;
    let mut t11909: f32 = 0.0;
    let mut t11910: f32 = 0.0;
    let mut t11911: f32 = 0.0;
    let mut t11912: f32 = 0.0;
    let mut t11913: f32 = 0.0;
    let mut t11914: f32 = 0.0;
    let mut t11915: f32 = 0.0;
    let mut t11916: f32 = 0.0;
    let mut t11917: f32 = 0.0;
    let mut t11918: f32 = 0.0;
    let mut t11919: f32 = 0.0;
    let mut t11920: f32 = 0.0;
    let mut t11921: f32 = 0.0;
    let mut t11922: f32 = 0.0;
    let mut t11923: f32 = 0.0;
    let mut t11924: f32 = 0.0;
    let mut t11925: f32 = 0.0;
    let mut t11926: f32 = 0.0;
    let mut t11927: f32 = 0.0;
    let mut t11928: f32 = 0.0;
    t11527 = terrain.height(origin[0], origin[2]);
    t11528 = (axis[0] * 1.0_f32);
    t11529 = (axis[1] * 0.0_f32);
    t11530 = (0.0_f32 * axis[0]);
    t11531 = (0.0_f32 * axis[1]);
    t11532 = (t11529 - t11528);
    t11533 = (axis[2] * 1.0_f32);
    t11534 = (axis[2] * 0.0_f32);
    t11535 = (t11533 - t11531);
    t11536 = (t11530 - t11534);
    t11537 = (t11535 * t11535);
    t11538 = (t11536 * t11536);
    t11539 = (t11538 + t11537);
    t11540 = (t11532 * t11532);
    t11541 = (t11539 + t11540);
    t11542 = sqrt(t11541);
    t11543 = (t11542 + 0.0010000000474974513_f32);
    t11544 = (t11535 / t11543);
    t11545 = (t11536 / t11543);
    t11546 = (t11532 / t11543);
    t11547 = (t11545 * axis[0]);
    t11548 = (t11544 * axis[1]);
    t11549 = (t11544 * axis[2]);
    t11550 = (t11545 * axis[2]);
    t11551 = (t11547 - t11548);
    t11552 = (t11546 * axis[1]);
    t11553 = (t11546 * axis[0]);
    t11554 = (t11552 - t11550);
    t11555 = (t11549 - t11553);
    t11556 = (axis[0] * 9.0_f32);
    t11557 = (axis[1] * 9.0_f32);
    t11558 = (axis[2] * 9.0_f32);
    t11559 = (t11544 * 0.30000001192092896_f32);
    t11560 = (t11545 * 0.30000001192092896_f32);
    t11561 = (t11546 * 0.30000001192092896_f32);
    t11562 = (t11559 + origin[0]);
    t11563 = (t11560 + t11527);
    t11564 = (t11561 + origin[2]);
    t11565 = (t11556 + t11562);
    t11566 = (t11557 + t11563);
    t11567 = (t11558 + t11564);
    t11568 = (axis[0] * 9.0_f32);
    t11569 = (axis[1] * 9.0_f32);
    t11570 = (axis[2] * 9.0_f32);
    t11571 = (t11544 * 0.30000001192092896_f32);
    t11572 = (t11545 * 0.30000001192092896_f32);
    t11573 = (t11546 * 0.30000001192092896_f32);
    t11574 = (t11571 + origin[0]);
    t11575 = (t11572 + t11527);
    t11576 = (t11573 + origin[2]);
    t11577 = (t11574 - t11568);
    t11578 = (t11575 - t11569);
    t11579 = (t11576 - t11570);
    t11580 = (axis[0] * 9.0_f32);
    t11581 = (axis[1] * 9.0_f32);
    t11582 = (axis[2] * 9.0_f32);
    t11583 = (t11544 * 0.30000001192092896_f32);
    t11584 = (t11545 * 0.30000001192092896_f32);
    t11585 = (t11546 * 0.30000001192092896_f32);
    t11586 = (origin[0] - t11583);
    t11587 = (t11527 - t11584);
    t11588 = (origin[2] - t11585);
    t11589 = (t11580 + t11586);
    t11590 = (t11581 + t11587);
    t11591 = (t11582 + t11588);
    t11592 = (axis[0] * 9.0_f32);
    t11593 = (axis[1] * 9.0_f32);
    t11594 = (axis[2] * 9.0_f32);
    t11595 = (t11544 * 0.30000001192092896_f32);
    t11596 = (t11545 * 0.30000001192092896_f32);
    t11597 = (t11546 * 0.30000001192092896_f32);
    t11598 = (origin[0] - t11595);
    t11599 = (t11527 - t11596);
    t11600 = (origin[2] - t11597);
    t11601 = (t11598 - t11592);
    t11602 = (t11599 - t11593);
    t11603 = (t11600 - t11594);
    t11604 = terrain.height(t11565, t11567);
    t11605 = terrain.height(t11577, t11579);
    t11606 = terrain.height(t11589, t11591);
    t11607 = terrain.height(t11601, t11603);
    t11608 = (t11565 - 0.0_f32);
    t11609 = (t11566 - 0.0_f32);
    t11610 = (t11567 - 0.0_f32);
    t11611 = (t11609 * 0.0_f32);
    t11612 = (t11608 * 0.0_f32);
    t11613 = (t11612 + t11611);
    t11614 = (t11610 * 0.0_f32);
    t11615 = (t11613 + t11614);
    t11616 = !(t11615 > 9.999999747378752e-05_f32);
    if t11616 {
    } else {
    }
    t11641 = (t11577 - 0.0_f32);
    t11642 = (t11578 - 0.0_f32);
    t11643 = (t11579 - 0.0_f32);
    t11644 = (t11642 * 0.0_f32);
    t11645 = (t11641 * 0.0_f32);
    t11646 = (t11645 + t11644);
    t11647 = (t11643 * 0.0_f32);
    t11648 = (t11646 + t11647);
    t11649 = !(t11648 > 9.999999747378752e-05_f32);
    if t11649 {
    } else {
    }
    t11674 = (t11589 - 0.0_f32);
    t11675 = (t11590 - 0.0_f32);
    t11676 = (t11591 - 0.0_f32);
    t11677 = (t11675 * 0.0_f32);
    t11678 = (t11674 * 0.0_f32);
    t11679 = (t11678 + t11677);
    t11680 = (t11676 * 0.0_f32);
    t11681 = (t11679 + t11680);
    t11682 = !(t11681 > 9.999999747378752e-05_f32);
    if t11682 {
    } else {
    }
    t11707 = (t11601 - 0.0_f32);
    t11708 = (t11602 - 0.0_f32);
    t11709 = (t11603 - 0.0_f32);
    t11710 = (t11708 * 0.0_f32);
    t11711 = (t11707 * 0.0_f32);
    t11712 = (t11711 + t11710);
    t11713 = (t11709 * 0.0_f32);
    t11714 = (t11712 + t11713);
    t11715 = !(t11714 > 9.999999747378752e-05_f32);
    if t11715 {
    } else {
    }
    t11740 = (t11565 - 0.0_f32);
    t11741 = (t11604 - 0.0_f32);
    t11742 = (t11567 - 0.0_f32);
    t11743 = (t11741 * 0.0_f32);
    t11744 = (t11740 * 0.0_f32);
    t11745 = (t11744 + t11743);
    t11746 = (t11742 * 0.0_f32);
    t11747 = (t11745 + t11746);
    t11748 = !(t11747 > 9.999999747378752e-05_f32);
    if t11748 {
    } else {
    }
    t11773 = (t11577 - 0.0_f32);
    t11774 = (t11605 - 0.0_f32);
    t11775 = (t11579 - 0.0_f32);
    t11776 = (t11774 * 0.0_f32);
    t11777 = (t11773 * 0.0_f32);
    t11778 = (t11777 + t11776);
    t11779 = (t11775 * 0.0_f32);
    t11780 = (t11778 + t11779);
    t11781 = !(t11780 > 9.999999747378752e-05_f32);
    if t11781 {
    } else {
    }
    t11806 = (t11589 - 0.0_f32);
    t11807 = (t11606 - 0.0_f32);
    t11808 = (t11591 - 0.0_f32);
    t11809 = (t11807 * 0.0_f32);
    t11810 = (t11806 * 0.0_f32);
    t11811 = (t11810 + t11809);
    t11812 = (t11808 * 0.0_f32);
    t11813 = (t11811 + t11812);
    t11814 = !(t11813 > 9.999999747378752e-05_f32);
    if t11814 {
    } else {
    }
    t11839 = (t11601 - 0.0_f32);
    t11840 = (t11607 - 0.0_f32);
    t11841 = (t11603 - 0.0_f32);
    t11842 = (t11840 * 0.0_f32);
    t11843 = (t11839 * 0.0_f32);
    t11844 = (t11843 + t11842);
    t11845 = (t11841 * 0.0_f32);
    t11846 = (t11844 + t11845);
    t11847 = !(t11846 > 9.999999747378752e-05_f32);
    if t11847 {
    } else {
    }
    t11872 = (axis[0] * 9.0_f32);
    t11873 = (axis[1] * 9.0_f32);
    t11874 = (axis[2] * 9.0_f32);
    t11875 = (t11554 * 1.899999976158142_f32);
    t11876 = (t11555 * 1.899999976158142_f32);
    t11877 = (t11551 * 1.899999976158142_f32);
    t11878 = (t11544 * 0.20000000298023224_f32);
    t11879 = (t11545 * 0.20000000298023224_f32);
    t11880 = (t11546 * 0.20000000298023224_f32);
    t11881 = (t11554 * 10.0_f32);
    t11882 = (t11555 * 10.0_f32);
    t11883 = (t11551 * 10.0_f32);
    t11884 = (t11881 + origin[0]);
    t11885 = (t11882 + t11527);
    t11886 = (t11883 + origin[2]);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 176,
        points: vec![
            [t11884, t11885, t11886],
            [t11878, t11879, t11880],
            [t11875, t11876, t11877],
            [t11872, t11873, t11874],
        ],
    });
    t11887 = (axis[0] * 0.4000000059604645_f32);
    t11888 = (axis[1] * 0.4000000059604645_f32);
    t11889 = (axis[2] * 0.4000000059604645_f32);
    t11890 = (t11554 * 7.0_f32);
    t11891 = (t11555 * 7.0_f32);
    t11892 = (t11551 * 7.0_f32);
    t11893 = (t11544 * 0.4000000059604645_f32);
    t11894 = (t11545 * 0.4000000059604645_f32);
    t11895 = (t11546 * 0.4000000059604645_f32);
    t11896 = (axis[0] * 9.0_f32);
    t11897 = (axis[1] * 9.0_f32);
    t11898 = (axis[2] * 9.0_f32);
    t11899 = (t11554 * 5.0_f32);
    t11900 = (t11555 * 5.0_f32);
    t11901 = (t11551 * 5.0_f32);
    t11902 = (t11899 + origin[0]);
    t11903 = (t11900 + t11527);
    t11904 = (t11901 + origin[2]);
    t11905 = (t11896 + t11902);
    t11906 = (t11897 + t11903);
    t11907 = (t11898 + t11904);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 1,
        points: vec![
            [t11905, t11906, t11907],
            [t11893, t11894, t11895],
            [t11890, t11891, t11892],
            [t11887, t11888, t11889],
        ],
    });
    t11908 = (axis[0] * 0.4000000059604645_f32);
    t11909 = (axis[1] * 0.4000000059604645_f32);
    t11910 = (axis[2] * 0.4000000059604645_f32);
    t11911 = (t11554 * 7.0_f32);
    t11912 = (t11555 * 7.0_f32);
    t11913 = (t11551 * 7.0_f32);
    t11914 = (t11544 * 0.4000000059604645_f32);
    t11915 = (t11545 * 0.4000000059604645_f32);
    t11916 = (t11546 * 0.4000000059604645_f32);
    t11917 = (axis[0] * 9.0_f32);
    t11918 = (axis[1] * 9.0_f32);
    t11919 = (axis[2] * 9.0_f32);
    t11920 = (t11554 * 5.0_f32);
    t11921 = (t11555 * 5.0_f32);
    t11922 = (t11551 * 5.0_f32);
    t11923 = (t11920 + origin[0]);
    t11924 = (t11921 + t11527);
    t11925 = (t11922 + origin[2]);
    t11926 = (t11923 - t11917);
    t11927 = (t11924 - t11918);
    t11928 = (t11925 - t11919);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 1,
        points: vec![
            [t11926, t11927, t11928],
            [t11914, t11915, t11916],
            [t11911, t11912, t11913],
            [t11908, t11909, t11910],
        ],
    });
}

pub fn kind_23(
    kind: u8,
    terrain: &Terrain,
    origin: V3,
    axis: V3,
    water: f32,
    rng: &mut RandomState,
    out: &mut Vec<Primitive>,
) {
    let mut t11929: f32 = 0.0;
    let mut t11930: f32 = 0.0;
    let mut t11931: f32 = 0.0;
    let mut t11932: f32 = 0.0;
    let mut t11933: f32 = 0.0;
    let mut t11934: f32 = 0.0;
    let mut t11935: f32 = 0.0;
    let mut t11936: f32 = 0.0;
    let mut t11937: f32 = 0.0;
    let mut t11938: f32 = 0.0;
    let mut t11939: f32 = 0.0;
    let mut t11940: f32 = 0.0;
    let mut t11941: f32 = 0.0;
    let mut t11942: f32 = 0.0;
    let mut t11943: f32 = 0.0;
    let mut t11944: f32 = 0.0;
    let mut t11945: f32 = 0.0;
    let mut t11946: f32 = 0.0;
    let mut t11947: f32 = 0.0;
    let mut t11948: f32 = 0.0;
    let mut t11949: f32 = 0.0;
    let mut t11950: f32 = 0.0;
    let mut t11951: f32 = 0.0;
    let mut t11952: f32 = 0.0;
    let mut t11953: f32 = 0.0;
    let mut t11954: f32 = 0.0;
    let mut t11955: f32 = 0.0;
    let mut t11956: f32 = 0.0;
    let mut t11957: f32 = 0.0;
    let mut t11958: f32 = 0.0;
    let mut t11959: f32 = 0.0;
    let mut t11960: f32 = 0.0;
    let mut t11961: f32 = 0.0;
    let mut t11962: f32 = 0.0;
    let mut t11963: f32 = 0.0;
    let mut t11964: f32 = 0.0;
    let mut t11965: f32 = 0.0;
    let mut t11966: f32 = 0.0;
    let mut t11967: f32 = 0.0;
    let mut t11968: f32 = 0.0;
    let mut t11969: f32 = 0.0;
    let mut t11970: f32 = 0.0;
    let mut t11971: f32 = 0.0;
    let mut t11972: f32 = 0.0;
    let mut t11973: f32 = 0.0;
    let mut t11974: f32 = 0.0;
    let mut t11975: f32 = 0.0;
    let mut t11976: f32 = 0.0;
    let mut t11977: f32 = 0.0;
    let mut t11978: f32 = 0.0;
    let mut t11979: f32 = 0.0;
    let mut t11980: f32 = 0.0;
    let mut t11981: f32 = 0.0;
    let mut t11982: f32 = 0.0;
    let mut t11983: f32 = 0.0;
    let mut t11984: f32 = 0.0;
    let mut t11985: f32 = 0.0;
    let mut t11986: f32 = 0.0;
    let mut t11987: f32 = 0.0;
    let mut t11988: f32 = 0.0;
    let mut t11989: f32 = 0.0;
    let mut t11990: f32 = 0.0;
    let mut t11991: f32 = 0.0;
    let mut t11992: f32 = 0.0;
    let mut t11993: f32 = 0.0;
    let mut t11994: f32 = 0.0;
    let mut t11995: f32 = 0.0;
    let mut t11996: f32 = 0.0;
    let mut t11997: f32 = 0.0;
    let mut t11998: f32 = 0.0;
    let mut t11999: f32 = 0.0;
    let mut t12000: f32 = 0.0;
    let mut t12001: f32 = 0.0;
    let mut t12002: f32 = 0.0;
    let mut t12003: f32 = 0.0;
    let mut t12004: f32 = 0.0;
    let mut t12005: f32 = 0.0;
    let mut t12006: f32 = 0.0;
    let mut t12007: f32 = 0.0;
    let mut t12008: f32 = 0.0;
    let mut t12009: f32 = 0.0;
    let mut t12010: f32 = 0.0;
    let mut t12011: f32 = 0.0;
    let mut t12012: f32 = 0.0;
    let mut t12013: f32 = 0.0;
    let mut t12014: f32 = 0.0;
    let mut t12015: f32 = 0.0;
    let mut t12016: f32 = 0.0;
    let mut t12017: f32 = 0.0;
    let mut t12018: bool = false;
    let mut t12043: f32 = 0.0;
    let mut t12044: f32 = 0.0;
    let mut t12045: f32 = 0.0;
    let mut t12046: f32 = 0.0;
    let mut t12047: f32 = 0.0;
    let mut t12048: f32 = 0.0;
    let mut t12049: f32 = 0.0;
    let mut t12050: f32 = 0.0;
    let mut t12051: bool = false;
    let mut t12076: f32 = 0.0;
    let mut t12077: f32 = 0.0;
    let mut t12078: f32 = 0.0;
    let mut t12079: f32 = 0.0;
    let mut t12080: f32 = 0.0;
    let mut t12081: f32 = 0.0;
    let mut t12082: f32 = 0.0;
    let mut t12083: f32 = 0.0;
    let mut t12084: bool = false;
    let mut t12109: f32 = 0.0;
    let mut t12110: f32 = 0.0;
    let mut t12111: f32 = 0.0;
    let mut t12112: f32 = 0.0;
    let mut t12113: f32 = 0.0;
    let mut t12114: f32 = 0.0;
    let mut t12115: f32 = 0.0;
    let mut t12116: f32 = 0.0;
    let mut t12117: bool = false;
    let mut t12142: f32 = 0.0;
    let mut t12143: f32 = 0.0;
    let mut t12144: f32 = 0.0;
    let mut t12145: f32 = 0.0;
    let mut t12146: f32 = 0.0;
    let mut t12147: f32 = 0.0;
    let mut t12148: f32 = 0.0;
    let mut t12149: f32 = 0.0;
    let mut t12150: bool = false;
    let mut t12175: f32 = 0.0;
    let mut t12176: f32 = 0.0;
    let mut t12177: f32 = 0.0;
    let mut t12178: f32 = 0.0;
    let mut t12179: f32 = 0.0;
    let mut t12180: f32 = 0.0;
    let mut t12181: f32 = 0.0;
    let mut t12182: f32 = 0.0;
    let mut t12183: bool = false;
    let mut t12208: f32 = 0.0;
    let mut t12209: f32 = 0.0;
    let mut t12210: f32 = 0.0;
    let mut t12211: f32 = 0.0;
    let mut t12212: f32 = 0.0;
    let mut t12213: f32 = 0.0;
    let mut t12214: f32 = 0.0;
    let mut t12215: f32 = 0.0;
    let mut t12216: bool = false;
    let mut t12241: f32 = 0.0;
    let mut t12242: f32 = 0.0;
    let mut t12243: f32 = 0.0;
    let mut t12244: f32 = 0.0;
    let mut t12245: f32 = 0.0;
    let mut t12246: f32 = 0.0;
    let mut t12247: f32 = 0.0;
    let mut t12248: f32 = 0.0;
    let mut t12249: bool = false;
    let mut t12274: f32 = 0.0;
    let mut t12275: f32 = 0.0;
    let mut t12276: f32 = 0.0;
    let mut t12277: f32 = 0.0;
    let mut t12278: f32 = 0.0;
    let mut t12279: f32 = 0.0;
    let mut t12280: f32 = 0.0;
    let mut t12281: f32 = 0.0;
    let mut t12282: f32 = 0.0;
    let mut t12283: f32 = 0.0;
    let mut t12284: f32 = 0.0;
    let mut t12285: f32 = 0.0;
    let mut t12286: f32 = 0.0;
    let mut t12287: f32 = 0.0;
    let mut t12288: f32 = 0.0;
    let mut t12289: f32 = 0.0;
    let mut t12290: f32 = 0.0;
    let mut t12291: f32 = 0.0;
    let mut t12292: f32 = 0.0;
    let mut t12293: f32 = 0.0;
    let mut t12294: f32 = 0.0;
    let mut t12295: f32 = 0.0;
    let mut t12296: f32 = 0.0;
    let mut t12297: f32 = 0.0;
    let mut t12298: f32 = 0.0;
    let mut t12299: f32 = 0.0;
    let mut t12300: f32 = 0.0;
    let mut t12301: f32 = 0.0;
    let mut t12302: f32 = 0.0;
    let mut t12303: f32 = 0.0;
    let mut t12304: f32 = 0.0;
    let mut t12305: f32 = 0.0;
    let mut t12306: f32 = 0.0;
    let mut t12307: f32 = 0.0;
    let mut t12308: f32 = 0.0;
    let mut t12309: f32 = 0.0;
    let mut t12310: f32 = 0.0;
    let mut t12311: f32 = 0.0;
    let mut t12312: f32 = 0.0;
    let mut t12313: f32 = 0.0;
    let mut t12314: f32 = 0.0;
    let mut t12315: f32 = 0.0;
    let mut t12316: f32 = 0.0;
    let mut t12317: f32 = 0.0;
    let mut t12318: f32 = 0.0;
    let mut t12319: f32 = 0.0;
    let mut t12320: f32 = 0.0;
    let mut t12321: f32 = 0.0;
    let mut t12322: f32 = 0.0;
    let mut t12323: f32 = 0.0;
    let mut t12324: f32 = 0.0;
    let mut t12325: f32 = 0.0;
    let mut t12326: f32 = 0.0;
    let mut t12327: f32 = 0.0;
    let mut t12328: f32 = 0.0;
    let mut t12329: f32 = 0.0;
    let mut t12330: f32 = 0.0;
    let mut t12331: f32 = 0.0;
    let mut t12332: f32 = 0.0;
    let mut t12333: f32 = 0.0;
    let mut t12334: f32 = 0.0;
    let mut t12335: f32 = 0.0;
    let mut t12336: f32 = 0.0;
    let mut t12337: f32 = 0.0;
    let mut t12338: f32 = 0.0;
    let mut t12339: f32 = 0.0;
    let mut t12340: f32 = 0.0;
    let mut t12341: f32 = 0.0;
    let mut t12342: f32 = 0.0;
    let mut t12343: f32 = 0.0;
    let mut t12344: f32 = 0.0;
    let mut t12345: f32 = 0.0;
    let mut t12346: f32 = 0.0;
    let mut t12347: f32 = 0.0;
    let mut t12348: f32 = 0.0;
    let mut t12349: f32 = 0.0;
    let mut t12350: f32 = 0.0;
    let mut t12351: f32 = 0.0;
    let mut t12352: f32 = 0.0;
    let mut t12353: f32 = 0.0;
    let mut t12354: f32 = 0.0;
    let mut t12355: f32 = 0.0;
    let mut t12356: f32 = 0.0;
    let mut t12357: f32 = 0.0;
    let mut t12358: f32 = 0.0;
    let mut t12359: f32 = 0.0;
    let mut t12360: f32 = 0.0;
    t11929 = terrain.height(origin[0], origin[2]);
    t11930 = (axis[0] * 1.0_f32);
    t11931 = (axis[1] * 0.0_f32);
    t11932 = (0.0_f32 * axis[0]);
    t11933 = (0.0_f32 * axis[1]);
    t11934 = (t11931 - t11930);
    t11935 = (axis[2] * 1.0_f32);
    t11936 = (axis[2] * 0.0_f32);
    t11937 = (t11935 - t11933);
    t11938 = (t11932 - t11936);
    t11939 = (t11937 * t11937);
    t11940 = (t11938 * t11938);
    t11941 = (t11940 + t11939);
    t11942 = (t11934 * t11934);
    t11943 = (t11941 + t11942);
    t11944 = sqrt(t11943);
    t11945 = (t11944 + 0.0010000000474974513_f32);
    t11946 = (t11937 / t11945);
    t11947 = (t11938 / t11945);
    t11948 = (t11934 / t11945);
    t11949 = (t11947 * axis[0]);
    t11950 = (t11946 * axis[1]);
    t11951 = (t11946 * axis[2]);
    t11952 = (t11947 * axis[2]);
    t11953 = (t11949 - t11950);
    t11954 = (t11948 * axis[1]);
    t11955 = (t11948 * axis[0]);
    t11956 = (t11954 - t11952);
    t11957 = (t11951 - t11955);
    t11958 = (axis[0] * 3.0_f32);
    t11959 = (axis[1] * 3.0_f32);
    t11960 = (axis[2] * 3.0_f32);
    t11961 = (t11946 * 0.20000000298023224_f32);
    t11962 = (t11947 * 0.20000000298023224_f32);
    t11963 = (t11948 * 0.20000000298023224_f32);
    t11964 = (t11961 + origin[0]);
    t11965 = (t11962 + t11929);
    t11966 = (t11963 + origin[2]);
    t11967 = (t11958 + t11964);
    t11968 = (t11959 + t11965);
    t11969 = (t11960 + t11966);
    t11970 = (axis[0] * 3.0_f32);
    t11971 = (axis[1] * 3.0_f32);
    t11972 = (axis[2] * 3.0_f32);
    t11973 = (t11946 * 0.20000000298023224_f32);
    t11974 = (t11947 * 0.20000000298023224_f32);
    t11975 = (t11948 * 0.20000000298023224_f32);
    t11976 = (t11973 + origin[0]);
    t11977 = (t11974 + t11929);
    t11978 = (t11975 + origin[2]);
    t11979 = (t11976 - t11970);
    t11980 = (t11977 - t11971);
    t11981 = (t11978 - t11972);
    t11982 = (axis[0] * 3.0_f32);
    t11983 = (axis[1] * 3.0_f32);
    t11984 = (axis[2] * 3.0_f32);
    t11985 = (t11946 * 0.20000000298023224_f32);
    t11986 = (t11947 * 0.20000000298023224_f32);
    t11987 = (t11948 * 0.20000000298023224_f32);
    t11988 = (origin[0] - t11985);
    t11989 = (t11929 - t11986);
    t11990 = (origin[2] - t11987);
    t11991 = (t11982 + t11988);
    t11992 = (t11983 + t11989);
    t11993 = (t11984 + t11990);
    t11994 = (axis[0] * 3.0_f32);
    t11995 = (axis[1] * 3.0_f32);
    t11996 = (axis[2] * 3.0_f32);
    t11997 = (t11946 * 0.20000000298023224_f32);
    t11998 = (t11947 * 0.20000000298023224_f32);
    t11999 = (t11948 * 0.20000000298023224_f32);
    t12000 = (origin[0] - t11997);
    t12001 = (t11929 - t11998);
    t12002 = (origin[2] - t11999);
    t12003 = (t12000 - t11994);
    t12004 = (t12001 - t11995);
    t12005 = (t12002 - t11996);
    t12006 = terrain.height(t11967, t11969);
    t12007 = terrain.height(t11979, t11981);
    t12008 = terrain.height(t11991, t11993);
    t12009 = terrain.height(t12003, t12005);
    t12010 = (t11967 - 0.0_f32);
    t12011 = (t11968 - 0.0_f32);
    t12012 = (t11969 - 0.0_f32);
    t12013 = (t12011 * 0.0_f32);
    t12014 = (t12010 * 0.0_f32);
    t12015 = (t12014 + t12013);
    t12016 = (t12012 * 0.0_f32);
    t12017 = (t12015 + t12016);
    t12018 = !(t12017 > 9.999999747378752e-05_f32);
    if t12018 {
    } else {
    }
    t12043 = (t11979 - 0.0_f32);
    t12044 = (t11980 - 0.0_f32);
    t12045 = (t11981 - 0.0_f32);
    t12046 = (t12044 * 0.0_f32);
    t12047 = (t12043 * 0.0_f32);
    t12048 = (t12047 + t12046);
    t12049 = (t12045 * 0.0_f32);
    t12050 = (t12048 + t12049);
    t12051 = !(t12050 > 9.999999747378752e-05_f32);
    if t12051 {
    } else {
    }
    t12076 = (t11991 - 0.0_f32);
    t12077 = (t11992 - 0.0_f32);
    t12078 = (t11993 - 0.0_f32);
    t12079 = (t12077 * 0.0_f32);
    t12080 = (t12076 * 0.0_f32);
    t12081 = (t12080 + t12079);
    t12082 = (t12078 * 0.0_f32);
    t12083 = (t12081 + t12082);
    t12084 = !(t12083 > 9.999999747378752e-05_f32);
    if t12084 {
    } else {
    }
    t12109 = (t12003 - 0.0_f32);
    t12110 = (t12004 - 0.0_f32);
    t12111 = (t12005 - 0.0_f32);
    t12112 = (t12110 * 0.0_f32);
    t12113 = (t12109 * 0.0_f32);
    t12114 = (t12113 + t12112);
    t12115 = (t12111 * 0.0_f32);
    t12116 = (t12114 + t12115);
    t12117 = !(t12116 > 9.999999747378752e-05_f32);
    if t12117 {
    } else {
    }
    t12142 = (t11967 - 0.0_f32);
    t12143 = (t12006 - 0.0_f32);
    t12144 = (t11969 - 0.0_f32);
    t12145 = (t12143 * 0.0_f32);
    t12146 = (t12142 * 0.0_f32);
    t12147 = (t12146 + t12145);
    t12148 = (t12144 * 0.0_f32);
    t12149 = (t12147 + t12148);
    t12150 = !(t12149 > 9.999999747378752e-05_f32);
    if t12150 {
    } else {
    }
    t12175 = (t11979 - 0.0_f32);
    t12176 = (t12007 - 0.0_f32);
    t12177 = (t11981 - 0.0_f32);
    t12178 = (t12176 * 0.0_f32);
    t12179 = (t12175 * 0.0_f32);
    t12180 = (t12179 + t12178);
    t12181 = (t12177 * 0.0_f32);
    t12182 = (t12180 + t12181);
    t12183 = !(t12182 > 9.999999747378752e-05_f32);
    if t12183 {
    } else {
    }
    t12208 = (t11991 - 0.0_f32);
    t12209 = (t12008 - 0.0_f32);
    t12210 = (t11993 - 0.0_f32);
    t12211 = (t12209 * 0.0_f32);
    t12212 = (t12208 * 0.0_f32);
    t12213 = (t12212 + t12211);
    t12214 = (t12210 * 0.0_f32);
    t12215 = (t12213 + t12214);
    t12216 = !(t12215 > 9.999999747378752e-05_f32);
    if t12216 {
    } else {
    }
    t12241 = (t12003 - 0.0_f32);
    t12242 = (t12009 - 0.0_f32);
    t12243 = (t12005 - 0.0_f32);
    t12244 = (t12242 * 0.0_f32);
    t12245 = (t12241 * 0.0_f32);
    t12246 = (t12245 + t12244);
    t12247 = (t12243 * 0.0_f32);
    t12248 = (t12246 + t12247);
    t12249 = !(t12248 > 9.999999747378752e-05_f32);
    if t12249 {
    } else {
    }
    t12274 = (axis[0] * 3.0_f32);
    t12275 = (axis[1] * 3.0_f32);
    t12276 = (axis[2] * 3.0_f32);
    t12277 = (t11956 * 0.15000000596046448_f32);
    t12278 = (t11957 * 0.15000000596046448_f32);
    t12279 = (t11953 * 0.15000000596046448_f32);
    t12280 = (t11946 * 0.15000000596046448_f32);
    t12281 = (t11947 * 0.15000000596046448_f32);
    t12282 = (t11948 * 0.15000000596046448_f32);
    t12283 = (t11956 * 2.0_f32);
    t12284 = (t11957 * 2.0_f32);
    t12285 = (t11953 * 2.0_f32);
    t12286 = (t12283 + origin[0]);
    t12287 = (t12284 + t11929);
    t12288 = (t12285 + origin[2]);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 164,
        points: vec![
            [t12286, t12287, t12288],
            [t12280, t12281, t12282],
            [t12277, t12278, t12279],
            [t12274, t12275, t12276],
        ],
    });
    t12289 = (axis[0] * 3.0_f32);
    t12290 = (axis[1] * 3.0_f32);
    t12291 = (axis[2] * 3.0_f32);
    t12292 = (t11956 * 0.15000000596046448_f32);
    t12293 = (t11957 * 0.15000000596046448_f32);
    t12294 = (t11953 * 0.15000000596046448_f32);
    t12295 = (t11946 * 0.15000000596046448_f32);
    t12296 = (t11947 * 0.15000000596046448_f32);
    t12297 = (t11948 * 0.15000000596046448_f32);
    t12298 = (t11956 * 1.2999999523162842_f32);
    t12299 = (t11957 * 1.2999999523162842_f32);
    t12300 = (t11953 * 1.2999999523162842_f32);
    t12301 = (t12298 + origin[0]);
    t12302 = (t12299 + t11929);
    t12303 = (t12300 + origin[2]);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 164,
        points: vec![
            [t12301, t12302, t12303],
            [t12295, t12296, t12297],
            [t12292, t12293, t12294],
            [t12289, t12290, t12291],
        ],
    });
    t12304 = (axis[0] * 3.0_f32);
    t12305 = (axis[1] * 3.0_f32);
    t12306 = (axis[2] * 3.0_f32);
    t12307 = (t11956 * 0.15000000596046448_f32);
    t12308 = (t11957 * 0.15000000596046448_f32);
    t12309 = (t11953 * 0.15000000596046448_f32);
    t12310 = (t11946 * 0.15000000596046448_f32);
    t12311 = (t11947 * 0.15000000596046448_f32);
    t12312 = (t11948 * 0.15000000596046448_f32);
    t12313 = (t11956 * 0.6000000238418579_f32);
    t12314 = (t11957 * 0.6000000238418579_f32);
    t12315 = (t11953 * 0.6000000238418579_f32);
    t12316 = (t12313 + origin[0]);
    t12317 = (t12314 + t11929);
    t12318 = (t12315 + origin[2]);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 164,
        points: vec![
            [t12316, t12317, t12318],
            [t12310, t12311, t12312],
            [t12307, t12308, t12309],
            [t12304, t12305, t12306],
        ],
    });
    t12319 = (axis[0] * 0.20000000298023224_f32);
    t12320 = (axis[1] * 0.20000000298023224_f32);
    t12321 = (axis[2] * 0.20000000298023224_f32);
    t12322 = (t11956 * 2.0_f32);
    t12323 = (t11957 * 2.0_f32);
    t12324 = (t11953 * 2.0_f32);
    t12325 = (t11946 * 0.20000000298023224_f32);
    t12326 = (t11947 * 0.20000000298023224_f32);
    t12327 = (t11948 * 0.20000000298023224_f32);
    t12328 = (axis[0] * 2.0_f32);
    t12329 = (axis[1] * 2.0_f32);
    t12330 = (axis[2] * 2.0_f32);
    t12331 = (t11956 * 0.5_f32);
    t12332 = (t11957 * 0.5_f32);
    t12333 = (t11953 * 0.5_f32);
    t12334 = (t12331 + origin[0]);
    t12335 = (t12332 + t11929);
    t12336 = (t12333 + origin[2]);
    t12337 = (t12328 + t12334);
    t12338 = (t12329 + t12335);
    t12339 = (t12330 + t12336);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 164,
        points: vec![
            [t12337, t12338, t12339],
            [t12325, t12326, t12327],
            [t12322, t12323, t12324],
            [t12319, t12320, t12321],
        ],
    });
    t12340 = (axis[0] * 0.20000000298023224_f32);
    t12341 = (axis[1] * 0.20000000298023224_f32);
    t12342 = (axis[2] * 0.20000000298023224_f32);
    t12343 = (t11956 * 2.0_f32);
    t12344 = (t11957 * 2.0_f32);
    t12345 = (t11953 * 2.0_f32);
    t12346 = (t11946 * 0.20000000298023224_f32);
    t12347 = (t11947 * 0.20000000298023224_f32);
    t12348 = (t11948 * 0.20000000298023224_f32);
    t12349 = (axis[0] * 2.0_f32);
    t12350 = (axis[1] * 2.0_f32);
    t12351 = (axis[2] * 2.0_f32);
    t12352 = (t11956 * 0.5_f32);
    t12353 = (t11957 * 0.5_f32);
    t12354 = (t11953 * 0.5_f32);
    t12355 = (t12352 + origin[0]);
    t12356 = (t12353 + t11929);
    t12357 = (t12354 + origin[2]);
    t12358 = (t12355 - t12349);
    t12359 = (t12356 - t12350);
    t12360 = (t12357 - t12351);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 164,
        points: vec![
            [t12358, t12359, t12360],
            [t12346, t12347, t12348],
            [t12343, t12344, t12345],
            [t12340, t12341, t12342],
        ],
    });
}

pub fn kind_24(
    kind: u8,
    terrain: &Terrain,
    origin: V3,
    axis: V3,
    water: f32,
    rng: &mut RandomState,
    out: &mut Vec<Primitive>,
) {
    let mut t12361: f32 = 0.0;
    let mut t12362: f32 = 0.0;
    let mut t12363: f32 = 0.0;
    let mut t12364: f32 = 0.0;
    let mut t12365: f32 = 0.0;
    let mut t12366: f32 = 0.0;
    let mut t12367: f32 = 0.0;
    let mut t12368: f32 = 0.0;
    let mut t12369: f32 = 0.0;
    let mut t12370: f32 = 0.0;
    let mut t12371: f32 = 0.0;
    let mut t12372: f32 = 0.0;
    let mut t12373: f32 = 0.0;
    let mut t12374: f32 = 0.0;
    let mut t12375: f32 = 0.0;
    let mut t12376: f32 = 0.0;
    let mut t12377: f32 = 0.0;
    let mut t12378: f32 = 0.0;
    let mut t12379: f32 = 0.0;
    let mut t12380: f32 = 0.0;
    let mut t12381: f32 = 0.0;
    let mut t12382: f32 = 0.0;
    let mut t12383: f32 = 0.0;
    let mut t12384: f32 = 0.0;
    let mut t12385: f32 = 0.0;
    let mut t12386: f32 = 0.0;
    let mut t12387: f32 = 0.0;
    let mut t12388: f32 = 0.0;
    let mut t12389: f32 = 0.0;
    let mut t12390: f32 = 0.0;
    let mut t12391: f32 = 0.0;
    let mut t12392: f32 = 0.0;
    let mut t12393: f32 = 0.0;
    let mut t12394: f32 = 0.0;
    let mut t12395: f32 = 0.0;
    let mut t12396: f32 = 0.0;
    let mut t12397: f32 = 0.0;
    let mut t12398: f32 = 0.0;
    let mut t12399: f32 = 0.0;
    let mut t12400: f32 = 0.0;
    let mut t12401: f32 = 0.0;
    let mut t12402: f32 = 0.0;
    let mut t12403: f32 = 0.0;
    let mut t12404: f32 = 0.0;
    let mut t12405: f32 = 0.0;
    let mut t12406: f32 = 0.0;
    let mut t12407: f32 = 0.0;
    let mut t12408: f32 = 0.0;
    let mut t12409: f32 = 0.0;
    let mut t12410: f32 = 0.0;
    let mut t12411: f32 = 0.0;
    let mut t12412: f32 = 0.0;
    let mut t12413: f32 = 0.0;
    let mut t12414: f32 = 0.0;
    let mut t12415: f32 = 0.0;
    let mut t12416: f32 = 0.0;
    let mut t12417: f32 = 0.0;
    let mut t12418: f32 = 0.0;
    let mut t12419: f32 = 0.0;
    let mut t12420: f32 = 0.0;
    let mut t12421: f32 = 0.0;
    let mut t12422: f32 = 0.0;
    let mut t12423: f32 = 0.0;
    let mut t12424: f32 = 0.0;
    let mut t12425: f32 = 0.0;
    let mut t12426: f32 = 0.0;
    let mut t12427: f32 = 0.0;
    let mut t12428: f32 = 0.0;
    let mut t12429: f32 = 0.0;
    let mut t12430: f32 = 0.0;
    let mut t12431: f32 = 0.0;
    let mut t12432: f32 = 0.0;
    let mut t12433: f32 = 0.0;
    let mut t12434: f32 = 0.0;
    let mut t12435: f32 = 0.0;
    let mut t12436: f32 = 0.0;
    let mut t12437: f32 = 0.0;
    let mut t12438: f32 = 0.0;
    let mut t12439: f32 = 0.0;
    let mut t12440: f32 = 0.0;
    let mut t12441: f32 = 0.0;
    let mut t12442: f32 = 0.0;
    let mut t12443: f32 = 0.0;
    t12361 = terrain.height(origin[0], origin[2]);
    t12362 = (axis[0] * 1.0_f32);
    t12363 = (axis[1] * 0.0_f32);
    t12364 = (0.0_f32 * axis[0]);
    t12365 = (0.0_f32 * axis[1]);
    t12366 = (t12363 - t12362);
    t12367 = (axis[2] * 1.0_f32);
    t12368 = (axis[2] * 0.0_f32);
    t12369 = (t12367 - t12365);
    t12370 = (t12364 - t12368);
    t12371 = (t12369 * t12369);
    t12372 = (t12370 * t12370);
    t12373 = (t12372 + t12371);
    t12374 = (t12366 * t12366);
    t12375 = (t12373 + t12374);
    t12376 = sqrt(t12375);
    t12377 = (t12376 + 0.0010000000474974513_f32);
    t12378 = (t12369 / t12377);
    t12379 = (t12370 / t12377);
    t12380 = (t12366 / t12377);
    t12381 = (t12379 * axis[0]);
    t12382 = (t12378 * axis[1]);
    t12383 = (t12378 * axis[2]);
    t12384 = (t12379 * axis[2]);
    t12385 = (t12381 - t12382);
    t12386 = (t12380 * axis[1]);
    t12387 = (t12380 * axis[0]);
    t12388 = (t12386 - t12384);
    t12389 = (t12383 - t12387);
    t12390 = (axis[0] * 0.699999988079071_f32);
    t12391 = (axis[1] * 0.699999988079071_f32);
    t12392 = (axis[2] * 0.699999988079071_f32);
    t12393 = (t12388 * 1.2000000476837158_f32);
    t12394 = (t12389 * 1.2000000476837158_f32);
    t12395 = (t12385 * 1.2000000476837158_f32);
    t12396 = (t12378 * 0.699999988079071_f32);
    t12397 = (t12379 * 0.699999988079071_f32);
    t12398 = (t12380 * 0.699999988079071_f32);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 144,
        points: vec![
            [origin[0], t12361, origin[2]],
            [t12396, t12397, t12398],
            [t12393, t12394, t12395],
            [t12390, t12391, t12392],
        ],
    });
    t12399 = (axis[0] * 0.4000000059604645_f32);
    t12400 = (axis[1] * 0.4000000059604645_f32);
    t12401 = (axis[2] * 0.4000000059604645_f32);
    t12402 = (t12388 * 0.4000000059604645_f32);
    t12403 = (t12389 * 0.4000000059604645_f32);
    t12404 = (t12385 * 0.4000000059604645_f32);
    t12405 = (t12378 * 0.4000000059604645_f32);
    t12406 = (t12379 * 0.4000000059604645_f32);
    t12407 = (t12380 * 0.4000000059604645_f32);
    t12408 = (t12388 * 1.600000023841858_f32);
    t12409 = (t12389 * 1.600000023841858_f32);
    t12410 = (t12385 * 1.600000023841858_f32);
    t12411 = (t12408 + origin[0]);
    t12412 = (t12409 + t12361);
    t12413 = (t12410 + origin[2]);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 144,
        points: vec![
            [t12411, t12412, t12413],
            [t12405, t12406, t12407],
            [t12402, t12403, t12404],
            [t12399, t12400, t12401],
        ],
    });
    t12414 = (axis[0] * 0.6000000238418579_f32);
    t12415 = (axis[1] * 0.6000000238418579_f32);
    t12416 = (axis[2] * 0.6000000238418579_f32);
    t12417 = (t12388 * 0.10000000149011612_f32);
    t12418 = (t12389 * 0.10000000149011612_f32);
    t12419 = (t12385 * 0.10000000149011612_f32);
    t12420 = (t12378 * 0.6000000238418579_f32);
    t12421 = (t12379 * 0.6000000238418579_f32);
    t12422 = (t12380 * 0.6000000238418579_f32);
    t12423 = (t12388 * 2.0_f32);
    t12424 = (t12389 * 2.0_f32);
    t12425 = (t12385 * 2.0_f32);
    t12426 = (t12423 + origin[0]);
    t12427 = (t12424 + t12361);
    t12428 = (t12425 + origin[2]);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 20,
        points: vec![
            [t12426, t12427, t12428],
            [t12420, t12421, t12422],
            [t12417, t12418, t12419],
            [t12414, t12415, t12416],
        ],
    });
    t12429 = (axis[0] * 0.30000001192092896_f32);
    t12430 = (axis[1] * 0.30000001192092896_f32);
    t12431 = (axis[2] * 0.30000001192092896_f32);
    t12432 = (t12388 * 0.15000000596046448_f32);
    t12433 = (t12389 * 0.15000000596046448_f32);
    t12434 = (t12385 * 0.15000000596046448_f32);
    t12435 = (t12378 * 0.30000001192092896_f32);
    t12436 = (t12379 * 0.30000001192092896_f32);
    t12437 = (t12380 * 0.30000001192092896_f32);
    t12438 = (t12388 * 2.25_f32);
    t12439 = (t12389 * 2.25_f32);
    t12440 = (t12385 * 2.25_f32);
    t12441 = (t12438 + origin[0]);
    t12442 = (t12439 + t12361);
    t12443 = (t12440 + origin[2]);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 20,
        points: vec![
            [t12441, t12442, t12443],
            [t12435, t12436, t12437],
            [t12432, t12433, t12434],
            [t12429, t12430, t12431],
        ],
    });
}

pub fn kind_25(
    kind: u8,
    terrain: &Terrain,
    origin: V3,
    axis: V3,
    water: f32,
    rng: &mut RandomState,
    out: &mut Vec<Primitive>,
) {
    let mut t12444: f32 = 0.0;
    let mut t12446: f32 = 0.0;
    let mut t12447: f32 = 0.0;
    let mut t12449: f32 = 0.0;
    let mut t12450: f32 = 0.0;
    let mut t12452: f32 = 0.0;
    let mut t12453: f32 = 0.0;
    let mut t12455: f32 = 0.0;
    let mut t12456: f32 = 0.0;
    let mut t12457: f32 = 0.0;
    let mut t12458: f32 = 0.0;
    let mut t12459: f32 = 0.0;
    let mut t12460: f32 = 0.0;
    let mut t12461: f32 = 0.0;
    let mut t12462: f32 = 0.0;
    let mut t12463: f32 = 0.0;
    let mut t12464: f32 = 0.0;
    let mut t12465: f32 = 0.0;
    let mut t12466: f32 = 0.0;
    let mut t12467: f32 = 0.0;
    let mut t12468: f32 = 0.0;
    let mut t12469: f32 = 0.0;
    let mut t12470: f32 = 0.0;
    let mut t12471: f32 = 0.0;
    let mut t12472: f32 = 0.0;
    let mut t12473: f32 = 0.0;
    let mut t12474: f32 = 0.0;
    let mut t12475: f32 = 0.0;
    let mut t12476: f32 = 0.0;
    let mut t12477: f32 = 0.0;
    let mut t12478: f32 = 0.0;
    let mut t12479: f32 = 0.0;
    let mut t12480: f32 = 0.0;
    let mut t12481: f32 = 0.0;
    let mut t12482: f32 = 0.0;
    let mut t12483: f32 = 0.0;
    let mut t12484: f32 = 0.0;
    let mut t12485: f32 = 0.0;
    let mut t12486: f32 = 0.0;
    let mut t12487: f32 = 0.0;
    let mut t12488: f32 = 0.0;
    let mut t12489: f32 = 0.0;
    let mut t12490: f32 = 0.0;
    let mut t12491: f32 = 0.0;
    let mut t12492: f32 = 0.0;
    let mut t12493: f32 = 0.0;
    let mut t12494: f32 = 0.0;
    let mut t12495: f32 = 0.0;
    let mut t12496: f32 = 0.0;
    let mut t12497: f32 = 0.0;
    let mut t12498: f32 = 0.0;
    let mut t12499: f32 = 0.0;
    let mut t12500: f32 = 0.0;
    let mut t12501: f32 = 0.0;
    let mut t12502: f32 = 0.0;
    let mut t12503: f32 = 0.0;
    let mut t12504: f32 = 0.0;
    let mut t12505: f32 = 0.0;
    let mut t12506: f32 = 0.0;
    let mut t12507: f32 = 0.0;
    let mut t12508: f32 = 0.0;
    let mut t12509: f32 = 0.0;
    let mut t12510: f32 = 0.0;
    let mut t12511: f32 = 0.0;
    let mut t12512: f32 = 0.0;
    let mut t12513: f32 = 0.0;
    let mut t12514: f32 = 0.0;
    let mut t12515: f32 = 0.0;
    let mut t12516: f32 = 0.0;
    let mut t12517: f32 = 0.0;
    let mut t12518: f32 = 0.0;
    let mut t12519: f32 = 0.0;
    let mut t12520: f32 = 0.0;
    let mut t12521: f32 = 0.0;
    let mut t12522: f32 = 0.0;
    let mut t12523: f32 = 0.0;
    let mut t12524: f32 = 0.0;
    let mut t12525: f32 = 0.0;
    let mut t12526: f32 = 0.0;
    let mut t12527: f32 = 0.0;
    let mut t12528: f32 = 0.0;
    let mut t12529: f32 = 0.0;
    let mut t12530: f32 = 0.0;
    let mut t12531: f32 = 0.0;
    let mut t12532: f32 = 0.0;
    let mut t12533: f32 = 0.0;
    let mut t12534: f32 = 0.0;
    let mut t12535: f32 = 0.0;
    let mut t12536: f32 = 0.0;
    let mut t12537: f32 = 0.0;
    let mut t12538: f32 = 0.0;
    let mut t12539: f32 = 0.0;
    let mut t12540: f32 = 0.0;
    let mut t12541: f32 = 0.0;
    let mut t12542: f32 = 0.0;
    let mut t12543: f32 = 0.0;
    let mut t12544: f32 = 0.0;
    let mut t12545: f32 = 0.0;
    let mut t12546: f32 = 0.0;
    let mut t12547: f32 = 0.0;
    let mut t12548: f32 = 0.0;
    let mut t12549: f32 = 0.0;
    let mut t12550: f32 = 0.0;
    let mut t12551: f32 = 0.0;
    let mut t12552: f32 = 0.0;
    let mut t12553: f32 = 0.0;
    let mut t12554: f32 = 0.0;
    let mut t12555: f32 = 0.0;
    let mut t12556: f32 = 0.0;
    let mut t12557: f32 = 0.0;
    let mut t12558: f32 = 0.0;
    let mut t12559: f32 = 0.0;
    let mut t12560: f32 = 0.0;
    let mut t12561: f32 = 0.0;
    let mut t12562: f32 = 0.0;
    let mut t12563: f32 = 0.0;
    let mut t12564: f32 = 0.0;
    let mut t12565: f32 = 0.0;
    let mut t12566: f32 = 0.0;
    let mut t12567: f32 = 0.0;
    let mut t12568: f32 = 0.0;
    let mut t12569: f32 = 0.0;
    let mut t12570: f32 = 0.0;
    let mut t12571: f32 = 0.0;
    let mut t12572: f32 = 0.0;
    let mut t12573: f32 = 0.0;
    let mut t12574: f32 = 0.0;
    let mut t12575: f32 = 0.0;
    let mut t12576: f32 = 0.0;
    let mut t12577: f32 = 0.0;
    let mut t12578: f32 = 0.0;
    let mut t12579: f32 = 0.0;
    let mut t12580: f32 = 0.0;
    let mut t12581: f32 = 0.0;
    let mut t12582: f32 = 0.0;
    let mut t12583: f32 = 0.0;
    let mut t12584: f32 = 0.0;
    let mut t12585: f32 = 0.0;
    let mut t12586: f32 = 0.0;
    let mut t12587: f32 = 0.0;
    let mut t12588: f32 = 0.0;
    let mut t12589: f32 = 0.0;
    let mut t12590: f32 = 0.0;
    let mut t12591: f32 = 0.0;
    let mut t12592: f32 = 0.0;
    let mut t12593: f32 = 0.0;
    let mut t12594: f32 = 0.0;
    let mut t12595: f32 = 0.0;
    let mut t12596: f32 = 0.0;
    let mut t12597: f32 = 0.0;
    let mut t12598: f32 = 0.0;
    let mut t12599: f32 = 0.0;
    let mut t12600: f32 = 0.0;
    let mut t12601: f32 = 0.0;
    let mut t12602: f32 = 0.0;
    let mut t12603: f32 = 0.0;
    let mut t12604: f32 = 0.0;
    let mut t12605: f32 = 0.0;
    let mut t12606: f32 = 0.0;
    let mut t12607: f32 = 0.0;
    let mut t12608: f32 = 0.0;
    let mut t12609: f32 = 0.0;
    let mut t12610: f32 = 0.0;
    let mut t12611: f32 = 0.0;
    let mut t12612: f32 = 0.0;
    let mut t12613: f32 = 0.0;
    let mut t12614: f32 = 0.0;
    let mut t12615: f32 = 0.0;
    let mut t12616: f32 = 0.0;
    let mut t12617: f32 = 0.0;
    let mut t12618: f32 = 0.0;
    let mut t12619: f32 = 0.0;
    let mut t12620: f32 = 0.0;
    let mut t12621: f32 = 0.0;
    let mut t12622: f32 = 0.0;
    let mut t12623: f32 = 0.0;
    let mut t12624: f32 = 0.0;
    let mut t12625: f32 = 0.0;
    let mut t12626: f32 = 0.0;
    let mut t12627: f32 = 0.0;
    let mut t12628: f32 = 0.0;
    let mut t12629: f32 = 0.0;
    let mut t12630: f32 = 0.0;
    let mut t12631: f32 = 0.0;
    let mut t12632: f32 = 0.0;
    let mut t12633: f32 = 0.0;
    let mut t12634: f32 = 0.0;
    let mut t12635: f32 = 0.0;
    let mut t12636: f32 = 0.0;
    let mut t12637: f32 = 0.0;
    let mut t12638: f32 = 0.0;
    let mut t12639: f32 = 0.0;
    let mut t12640: f32 = 0.0;
    let mut t12641: f32 = 0.0;
    let mut t12642: f32 = 0.0;
    let mut t12643: f32 = 0.0;
    let mut t12644: f32 = 0.0;
    let mut t12645: f32 = 0.0;
    let mut t12646: f32 = 0.0;
    let mut t12647: f32 = 0.0;
    let mut t12648: f32 = 0.0;
    let mut t12649: f32 = 0.0;
    let mut t12650: f32 = 0.0;
    let mut t12651: f32 = 0.0;
    let mut t12652: f32 = 0.0;
    let mut t12653: f32 = 0.0;
    let mut t12654: f32 = 0.0;
    let mut t12655: f32 = 0.0;
    let mut t12656: f32 = 0.0;
    let mut t12657: f32 = 0.0;
    let mut t12658: f32 = 0.0;
    let mut t12659: f32 = 0.0;
    let mut t12660: f32 = 0.0;
    let mut t12661: f32 = 0.0;
    let mut t12662: f32 = 0.0;
    let mut t12663: f32 = 0.0;
    let mut t12664: f32 = 0.0;
    let mut t12665: f32 = 0.0;
    let mut t12666: f32 = 0.0;
    let mut t12667: f32 = 0.0;
    let mut t12668: f32 = 0.0;
    let mut t12669: f32 = 0.0;
    let mut t12670: f32 = 0.0;
    let mut t12671: f32 = 0.0;
    let mut t12672: f32 = 0.0;
    let mut t12673: f32 = 0.0;
    let mut t12674: f32 = 0.0;
    let mut t12675: f32 = 0.0;
    let mut t12676: f32 = 0.0;
    let mut t12677: f32 = 0.0;
    let mut t12678: f32 = 0.0;
    let mut t12679: f32 = 0.0;
    let mut t12680: f32 = 0.0;
    let mut t12681: f32 = 0.0;
    let mut t12682: f32 = 0.0;
    let mut t12683: f32 = 0.0;
    let mut t12684: f32 = 0.0;
    let mut t12685: f32 = 0.0;
    let mut t12686: f32 = 0.0;
    let mut t12687: f32 = 0.0;
    let mut t12688: f32 = 0.0;
    let mut t12689: f32 = 0.0;
    let mut t12690: f32 = 0.0;
    let mut t12691: f32 = 0.0;
    let mut t12692: f32 = 0.0;
    let mut t12693: f32 = 0.0;
    let mut t12694: f32 = 0.0;
    let mut t12695: f32 = 0.0;
    let mut t12696: f32 = 0.0;
    let mut t12697: f32 = 0.0;
    let mut t12698: f32 = 0.0;
    let mut t12699: f32 = 0.0;
    let mut t12700: f32 = 0.0;
    let mut t12701: f32 = 0.0;
    let mut t12702: f32 = 0.0;
    let mut t12703: f32 = 0.0;
    let mut t12704: f32 = 0.0;
    let mut t12705: f32 = 0.0;
    let mut t12706: f32 = 0.0;
    let mut t12707: f32 = 0.0;
    let mut t12708: f32 = 0.0;
    let mut t12709: f32 = 0.0;
    let mut t12710: f32 = 0.0;
    let mut t12711: f32 = 0.0;
    let mut t12712: f32 = 0.0;
    let mut t12713: f32 = 0.0;
    let mut t12714: f32 = 0.0;
    let mut t12715: f32 = 0.0;
    let mut t12716: f32 = 0.0;
    let mut t12717: f32 = 0.0;
    let mut t12718: f32 = 0.0;
    let mut t12719: f32 = 0.0;
    let mut t12720: f32 = 0.0;
    let mut t12721: f32 = 0.0;
    let mut t12722: f32 = 0.0;
    let mut t12723: f32 = 0.0;
    let mut t12724: f32 = 0.0;
    let mut t12725: f32 = 0.0;
    let mut t12726: f32 = 0.0;
    let mut t12727: f32 = 0.0;
    let mut t12728: f32 = 0.0;
    let mut t12729: f32 = 0.0;
    let mut t12730: f32 = 0.0;
    let mut t12731: f32 = 0.0;
    let mut t12732: f32 = 0.0;
    let mut t12733: f32 = 0.0;
    let mut t12734: f32 = 0.0;
    let mut t12735: f32 = 0.0;
    let mut t12736: f32 = 0.0;
    let mut t12737: f32 = 0.0;
    let mut t12738: f32 = 0.0;
    let mut t12739: f32 = 0.0;
    let mut t12740: f32 = 0.0;
    let mut t12741: f32 = 0.0;
    let mut t12742: f32 = 0.0;
    let mut t12743: f32 = 0.0;
    let mut t12744: f32 = 0.0;
    let mut t12745: f32 = 0.0;
    let mut t12746: f32 = 0.0;
    let mut t12747: f32 = 0.0;
    let mut t12748: f32 = 0.0;
    let mut t12749: f32 = 0.0;
    let mut t12750: f32 = 0.0;
    let mut t12751: f32 = 0.0;
    let mut t12752: f32 = 0.0;
    let mut t12753: f32 = 0.0;
    let mut t12754: f32 = 0.0;
    let mut t12755: f32 = 0.0;
    let mut t12756: f32 = 0.0;
    let mut t12757: f32 = 0.0;
    let mut t12758: f32 = 0.0;
    let mut t12759: f32 = 0.0;
    let mut t12760: f32 = 0.0;
    let mut t12761: f32 = 0.0;
    let mut t12762: f32 = 0.0;
    let mut t12763: f32 = 0.0;
    let mut t12764: f32 = 0.0;
    let mut t12765: f32 = 0.0;
    let mut t12766: bool = false;
    let mut t12791: f32 = 0.0;
    let mut t12792: f32 = 0.0;
    let mut t12793: f32 = 0.0;
    let mut t12794: f32 = 0.0;
    let mut t12795: f32 = 0.0;
    let mut t12796: bool = false;
    let mut t12821: f32 = 0.0;
    let mut t12822: f32 = 0.0;
    let mut t12823: f32 = 0.0;
    let mut t12824: f32 = 0.0;
    let mut t12825: f32 = 0.0;
    let mut t12826: bool = false;
    let mut t12851: f32 = 0.0;
    let mut t12852: f32 = 0.0;
    let mut t12853: f32 = 0.0;
    let mut t12854: f32 = 0.0;
    let mut t12855: f32 = 0.0;
    let mut t12856: bool = false;
    let mut t12881: f32 = 0.0;
    let mut t12882: f32 = 0.0;
    let mut t12883: f32 = 0.0;
    let mut t12884: f32 = 0.0;
    let mut t12885: f32 = 0.0;
    let mut t12886: bool = false;
    let mut t12911: f32 = 0.0;
    let mut t12912: f32 = 0.0;
    let mut t12913: f32 = 0.0;
    let mut t12914: f32 = 0.0;
    let mut t12915: f32 = 0.0;
    let mut t12916: bool = false;
    let mut t12941: f32 = 0.0;
    let mut t12942: f32 = 0.0;
    let mut t12943: f32 = 0.0;
    let mut t12944: f32 = 0.0;
    let mut t12945: f32 = 0.0;
    let mut t12946: bool = false;
    let mut t12971: f32 = 0.0;
    let mut t12972: f32 = 0.0;
    let mut t12973: f32 = 0.0;
    let mut t12974: f32 = 0.0;
    let mut t12975: f32 = 0.0;
    let mut t12976: bool = false;
    let mut t13001: f32 = 0.0;
    let mut t13002: f32 = 0.0;
    let mut t13003: f32 = 0.0;
    let mut t13004: f32 = 0.0;
    let mut t13005: f32 = 0.0;
    let mut t13006: bool = false;
    let mut t13031: f32 = 0.0;
    let mut t13032: f32 = 0.0;
    let mut t13033: f32 = 0.0;
    let mut t13034: f32 = 0.0;
    let mut t13035: f32 = 0.0;
    let mut t13036: bool = false;
    let mut t13061: f32 = 0.0;
    let mut t13062: f32 = 0.0;
    let mut t13063: f32 = 0.0;
    let mut t13064: f32 = 0.0;
    let mut t13065: f32 = 0.0;
    let mut t13066: bool = false;
    let mut t13091: f32 = 0.0;
    let mut t13092: f32 = 0.0;
    let mut t13093: f32 = 0.0;
    let mut t13094: f32 = 0.0;
    let mut t13095: f32 = 0.0;
    let mut t13096: bool = false;
    let mut t13121: f32 = 0.0;
    let mut t13122: f32 = 0.0;
    let mut t13123: f32 = 0.0;
    let mut t13124: f32 = 0.0;
    let mut t13125: f32 = 0.0;
    let mut t13126: bool = false;
    let mut t13151: f32 = 0.0;
    let mut t13152: f32 = 0.0;
    let mut t13153: f32 = 0.0;
    let mut t13154: f32 = 0.0;
    let mut t13155: f32 = 0.0;
    let mut t13156: f32 = 0.0;
    let mut t13157: f32 = 0.0;
    let mut t13158: f32 = 0.0;
    let mut t13159: f32 = 0.0;
    t12444 = (axis[0] * 1.0_f32);
    t12446 = (axis[2] * 1.0_f32);
    t12447 = (t12444 + origin[0]);
    t12449 = (t12446 + origin[2]);
    t12450 = (axis[0] * 1.0_f32);
    t12452 = (axis[2] * 1.0_f32);
    t12453 = (origin[0] - t12450);
    t12455 = (origin[2] - t12452);
    t12456 = terrain.height(t12447, t12449);
    t12457 = terrain.height(t12453, t12455);
    t12458 = (t12456 - t12457);
    t12459 = (t12458 / 1.399999976158142_f32);
    t12460 = (t12459 * t12459);
    t12461 = (axis[0] * axis[0]);
    t12462 = (axis[2] * axis[2]);
    t12463 = (t12460 + t12461);
    t12464 = (t12463 + t12462);
    t12465 = sqrt(t12464);
    t12466 = (t12465 + 0.0010000000474974513_f32);
    t12467 = (axis[0] / t12466);
    t12468 = (t12459 / t12466);
    t12469 = (axis[2] / t12466);
    t12470 = (t12457 + t12456);
    t12471 = (t12470 * 0.5_f32);
    t12472 = (t12468 * 0.0_f32);
    t12473 = (t12467 * 1.0_f32);
    t12474 = (0.0_f32 * t12467);
    t12475 = (t12472 - t12473);
    t12476 = (0.0_f32 * t12468);
    t12477 = (t12469 * 0.0_f32);
    t12478 = (t12469 * 1.0_f32);
    t12479 = (t12474 - t12477);
    t12480 = (t12478 - t12476);
    t12481 = (t12480 * t12480);
    t12482 = (t12479 * t12479);
    t12483 = (t12482 + t12481);
    t12484 = (t12475 * t12475);
    t12485 = (t12483 + t12484);
    t12486 = sqrt(t12485);
    t12487 = (t12486 + 0.0010000000474974513_f32);
    t12488 = (t12480 / t12487);
    t12489 = (t12479 / t12487);
    t12490 = (t12475 / t12487);
    t12491 = (t12489 * t12467);
    t12492 = (t12488 * t12468);
    t12493 = (t12488 * t12469);
    t12494 = (t12489 * t12469);
    t12495 = (t12491 - t12492);
    t12496 = (t12490 * t12468);
    t12497 = (t12490 * t12467);
    t12498 = (t12496 - t12494);
    t12499 = (t12493 - t12497);
    t12500 = (t12498 * 1.5_f32);
    t12501 = (t12499 * 1.5_f32);
    t12502 = (t12495 * 1.5_f32);
    t12503 = (t12500 + origin[0]);
    t12504 = (t12501 + t12471);
    t12505 = (t12502 + origin[2]);
    t12506 = (t12503 - 0.0_f32);
    t12507 = (t12504 - 0.0_f32);
    t12508 = (t12505 - 0.0_f32);
    t12509 = (t12498 * 1.0_f32);
    t12510 = (t12499 * 1.0_f32);
    t12511 = (t12495 * 1.0_f32);
    t12512 = (t12488 * 0.10000000149011612_f32);
    t12513 = (t12489 * 0.10000000149011612_f32);
    t12514 = (t12490 * 0.10000000149011612_f32);
    t12515 = (t12467 * 0.10000000149011612_f32);
    t12516 = (t12468 * 0.10000000149011612_f32);
    t12517 = (t12469 * 0.10000000149011612_f32);
    t12518 = (origin[0] - t12515);
    t12519 = (t12471 - t12516);
    t12520 = (origin[2] - t12517);
    t12521 = (t12518 - t12512);
    t12522 = (t12519 - t12513);
    t12523 = (t12520 - t12514);
    t12524 = (t12509 + t12521);
    t12525 = (t12510 + t12522);
    t12526 = (t12511 + t12523);
    t12527 = (t12524 - 0.0_f32);
    t12528 = (t12525 - 0.0_f32);
    t12529 = (t12526 - 0.0_f32);
    t12530 = (t12498 * 1.0_f32);
    t12531 = (t12499 * 1.0_f32);
    t12532 = (t12495 * 1.0_f32);
    t12533 = (t12488 * 0.10000000149011612_f32);
    t12534 = (t12489 * 0.10000000149011612_f32);
    t12535 = (t12490 * 0.10000000149011612_f32);
    t12536 = (t12467 * 0.10000000149011612_f32);
    t12537 = (t12468 * 0.10000000149011612_f32);
    t12538 = (t12469 * 0.10000000149011612_f32);
    t12539 = (origin[0] - t12536);
    t12540 = (t12471 - t12537);
    t12541 = (origin[2] - t12538);
    t12542 = (t12533 + t12539);
    t12543 = (t12534 + t12540);
    t12544 = (t12535 + t12541);
    t12545 = (t12530 + t12542);
    t12546 = (t12531 + t12543);
    t12547 = (t12532 + t12544);
    t12548 = (t12545 - 0.0_f32);
    t12549 = (t12546 - 0.0_f32);
    t12550 = (t12547 - 0.0_f32);
    t12551 = (t12498 * 1.0_f32);
    t12552 = (t12499 * 1.0_f32);
    t12553 = (t12495 * 1.0_f32);
    t12554 = (t12488 * 0.10000000149011612_f32);
    t12555 = (t12489 * 0.10000000149011612_f32);
    t12556 = (t12490 * 0.10000000149011612_f32);
    t12557 = (t12467 * 0.10000000149011612_f32);
    t12558 = (t12468 * 0.10000000149011612_f32);
    t12559 = (t12469 * 0.10000000149011612_f32);
    t12560 = (t12557 + origin[0]);
    t12561 = (t12558 + t12471);
    t12562 = (t12559 + origin[2]);
    t12563 = (t12554 + t12560);
    t12564 = (t12555 + t12561);
    t12565 = (t12556 + t12562);
    t12566 = (t12551 + t12563);
    t12567 = (t12552 + t12564);
    t12568 = (t12553 + t12565);
    t12569 = (t12566 - 0.0_f32);
    t12570 = (t12567 - 0.0_f32);
    t12571 = (t12568 - 0.0_f32);
    t12572 = (t12498 * 1.0_f32);
    t12573 = (t12499 * 1.0_f32);
    t12574 = (t12495 * 1.0_f32);
    t12575 = (t12488 * 0.10000000149011612_f32);
    t12576 = (t12489 * 0.10000000149011612_f32);
    t12577 = (t12490 * 0.10000000149011612_f32);
    t12578 = (t12467 * 0.10000000149011612_f32);
    t12579 = (t12468 * 0.10000000149011612_f32);
    t12580 = (t12469 * 0.10000000149011612_f32);
    t12581 = (t12578 + origin[0]);
    t12582 = (t12579 + t12471);
    t12583 = (t12580 + origin[2]);
    t12584 = (t12581 - t12575);
    t12585 = (t12582 - t12576);
    t12586 = (t12583 - t12577);
    t12587 = (t12572 + t12584);
    t12588 = (t12573 + t12585);
    t12589 = (t12574 + t12586);
    t12590 = (t12587 - 0.0_f32);
    t12591 = (t12588 - 0.0_f32);
    t12592 = (t12589 - 0.0_f32);
    t12593 = (t12498 * 0.4000000059604645_f32);
    t12594 = (t12499 * 0.4000000059604645_f32);
    t12595 = (t12495 * 0.4000000059604645_f32);
    t12596 = (t12488 * 0.2199999988079071_f32);
    t12597 = (t12489 * 0.2199999988079071_f32);
    t12598 = (t12490 * 0.2199999988079071_f32);
    t12599 = (t12467 * 0.2199999988079071_f32);
    t12600 = (t12468 * 0.2199999988079071_f32);
    t12601 = (t12469 * 0.2199999988079071_f32);
    t12602 = (origin[0] - t12599);
    t12603 = (t12471 - t12600);
    t12604 = (origin[2] - t12601);
    t12605 = (t12602 - t12596);
    t12606 = (t12603 - t12597);
    t12607 = (t12604 - t12598);
    t12608 = (t12593 + t12605);
    t12609 = (t12594 + t12606);
    t12610 = (t12595 + t12607);
    t12611 = (t12608 - 0.0_f32);
    t12612 = (t12609 - 0.0_f32);
    t12613 = (t12610 - 0.0_f32);
    t12614 = (t12498 * 0.4000000059604645_f32);
    t12615 = (t12499 * 0.4000000059604645_f32);
    t12616 = (t12495 * 0.4000000059604645_f32);
    t12617 = (t12488 * 0.2199999988079071_f32);
    t12618 = (t12489 * 0.2199999988079071_f32);
    t12619 = (t12490 * 0.2199999988079071_f32);
    t12620 = (t12467 * 0.2199999988079071_f32);
    t12621 = (t12468 * 0.2199999988079071_f32);
    t12622 = (t12469 * 0.2199999988079071_f32);
    t12623 = (origin[0] - t12620);
    t12624 = (t12471 - t12621);
    t12625 = (origin[2] - t12622);
    t12626 = (t12617 + t12623);
    t12627 = (t12618 + t12624);
    t12628 = (t12619 + t12625);
    t12629 = (t12614 + t12626);
    t12630 = (t12615 + t12627);
    t12631 = (t12616 + t12628);
    t12632 = (t12629 - 0.0_f32);
    t12633 = (t12630 - 0.0_f32);
    t12634 = (t12631 - 0.0_f32);
    t12635 = (t12498 * 0.4000000059604645_f32);
    t12636 = (t12499 * 0.4000000059604645_f32);
    t12637 = (t12495 * 0.4000000059604645_f32);
    t12638 = (t12488 * 0.2199999988079071_f32);
    t12639 = (t12489 * 0.2199999988079071_f32);
    t12640 = (t12490 * 0.2199999988079071_f32);
    t12641 = (t12467 * 0.2199999988079071_f32);
    t12642 = (t12468 * 0.2199999988079071_f32);
    t12643 = (t12469 * 0.2199999988079071_f32);
    t12644 = (t12641 + origin[0]);
    t12645 = (t12642 + t12471);
    t12646 = (t12643 + origin[2]);
    t12647 = (t12638 + t12644);
    t12648 = (t12639 + t12645);
    t12649 = (t12640 + t12646);
    t12650 = (t12635 + t12647);
    t12651 = (t12636 + t12648);
    t12652 = (t12637 + t12649);
    t12653 = (t12650 - 0.0_f32);
    t12654 = (t12651 - 0.0_f32);
    t12655 = (t12652 - 0.0_f32);
    t12656 = (t12498 * 0.4000000059604645_f32);
    t12657 = (t12499 * 0.4000000059604645_f32);
    t12658 = (t12495 * 0.4000000059604645_f32);
    t12659 = (t12488 * 0.2199999988079071_f32);
    t12660 = (t12489 * 0.2199999988079071_f32);
    t12661 = (t12490 * 0.2199999988079071_f32);
    t12662 = (t12467 * 0.2199999988079071_f32);
    t12663 = (t12468 * 0.2199999988079071_f32);
    t12664 = (t12469 * 0.2199999988079071_f32);
    t12665 = (t12662 + origin[0]);
    t12666 = (t12663 + t12471);
    t12667 = (t12664 + origin[2]);
    t12668 = (t12665 - t12659);
    t12669 = (t12666 - t12660);
    t12670 = (t12667 - t12661);
    t12671 = (t12656 + t12668);
    t12672 = (t12657 + t12669);
    t12673 = (t12658 + t12670);
    t12674 = (t12671 - 0.0_f32);
    t12675 = (t12672 - 0.0_f32);
    t12676 = (t12673 - 0.0_f32);
    t12677 = (t12498 * 0.15000000596046448_f32);
    t12678 = (t12499 * 0.15000000596046448_f32);
    t12679 = (t12495 * 0.15000000596046448_f32);
    t12680 = (t12488 * 0.30000001192092896_f32);
    t12681 = (t12489 * 0.30000001192092896_f32);
    t12682 = (t12490 * 0.30000001192092896_f32);
    t12683 = (t12467 * 0.30000001192092896_f32);
    t12684 = (t12468 * 0.30000001192092896_f32);
    t12685 = (t12469 * 0.30000001192092896_f32);
    t12686 = (origin[0] - t12683);
    t12687 = (t12471 - t12684);
    t12688 = (origin[2] - t12685);
    t12689 = (t12686 - t12680);
    t12690 = (t12687 - t12681);
    t12691 = (t12688 - t12682);
    t12692 = (t12677 + t12689);
    t12693 = (t12678 + t12690);
    t12694 = (t12679 + t12691);
    t12695 = (t12692 - 0.0_f32);
    t12696 = (t12693 - 0.0_f32);
    t12697 = (t12694 - 0.0_f32);
    t12698 = (t12498 * 0.15000000596046448_f32);
    t12699 = (t12499 * 0.15000000596046448_f32);
    t12700 = (t12495 * 0.15000000596046448_f32);
    t12701 = (t12488 * 0.30000001192092896_f32);
    t12702 = (t12489 * 0.30000001192092896_f32);
    t12703 = (t12490 * 0.30000001192092896_f32);
    t12704 = (t12467 * 0.30000001192092896_f32);
    t12705 = (t12468 * 0.30000001192092896_f32);
    t12706 = (t12469 * 0.30000001192092896_f32);
    t12707 = (origin[0] - t12704);
    t12708 = (t12471 - t12705);
    t12709 = (origin[2] - t12706);
    t12710 = (t12701 + t12707);
    t12711 = (t12702 + t12708);
    t12712 = (t12703 + t12709);
    t12713 = (t12698 + t12710);
    t12714 = (t12699 + t12711);
    t12715 = (t12700 + t12712);
    t12716 = (t12713 - 0.0_f32);
    t12717 = (t12714 - 0.0_f32);
    t12718 = (t12715 - 0.0_f32);
    t12719 = (t12498 * 0.15000000596046448_f32);
    t12720 = (t12499 * 0.15000000596046448_f32);
    t12721 = (t12495 * 0.15000000596046448_f32);
    t12722 = (t12488 * 0.30000001192092896_f32);
    t12723 = (t12489 * 0.30000001192092896_f32);
    t12724 = (t12490 * 0.30000001192092896_f32);
    t12725 = (t12467 * 0.30000001192092896_f32);
    t12726 = (t12468 * 0.30000001192092896_f32);
    t12727 = (t12469 * 0.30000001192092896_f32);
    t12728 = (t12725 + origin[0]);
    t12729 = (t12726 + t12471);
    t12730 = (t12727 + origin[2]);
    t12731 = (t12722 + t12728);
    t12732 = (t12723 + t12729);
    t12733 = (t12724 + t12730);
    t12734 = (t12719 + t12731);
    t12735 = (t12720 + t12732);
    t12736 = (t12721 + t12733);
    t12737 = (t12734 - 0.0_f32);
    t12738 = (t12735 - 0.0_f32);
    t12739 = (t12736 - 0.0_f32);
    t12740 = (t12498 * 0.15000000596046448_f32);
    t12741 = (t12499 * 0.15000000596046448_f32);
    t12742 = (t12495 * 0.15000000596046448_f32);
    t12743 = (t12488 * 0.30000001192092896_f32);
    t12744 = (t12489 * 0.30000001192092896_f32);
    t12745 = (t12490 * 0.30000001192092896_f32);
    t12746 = (t12467 * 0.30000001192092896_f32);
    t12747 = (t12468 * 0.30000001192092896_f32);
    t12748 = (t12469 * 0.30000001192092896_f32);
    t12749 = (t12746 + origin[0]);
    t12750 = (t12747 + t12471);
    t12751 = (t12748 + origin[2]);
    t12752 = (t12749 - t12743);
    t12753 = (t12750 - t12744);
    t12754 = (t12751 - t12745);
    t12755 = (t12740 + t12752);
    t12756 = (t12741 + t12753);
    t12757 = (t12742 + t12754);
    t12758 = (t12755 - 0.0_f32);
    t12759 = (t12756 - 0.0_f32);
    t12760 = (t12757 - 0.0_f32);
    t12761 = (t12507 * 0.0_f32);
    t12762 = (t12506 * 0.0_f32);
    t12763 = (t12762 + t12761);
    t12764 = (t12508 * 0.0_f32);
    t12765 = (t12763 + t12764);
    t12766 = !(t12765 > 9.999999747378752e-05_f32);
    if t12766 {
    } else {
    }
    t12791 = (t12528 * 0.0_f32);
    t12792 = (t12527 * 0.0_f32);
    t12793 = (t12792 + t12791);
    t12794 = (t12529 * 0.0_f32);
    t12795 = (t12793 + t12794);
    t12796 = !(t12795 > 9.999999747378752e-05_f32);
    if t12796 {
    } else {
    }
    t12821 = (t12549 * 0.0_f32);
    t12822 = (t12548 * 0.0_f32);
    t12823 = (t12822 + t12821);
    t12824 = (t12550 * 0.0_f32);
    t12825 = (t12823 + t12824);
    t12826 = !(t12825 > 9.999999747378752e-05_f32);
    if t12826 {
    } else {
    }
    t12851 = (t12570 * 0.0_f32);
    t12852 = (t12569 * 0.0_f32);
    t12853 = (t12852 + t12851);
    t12854 = (t12571 * 0.0_f32);
    t12855 = (t12853 + t12854);
    t12856 = !(t12855 > 9.999999747378752e-05_f32);
    if t12856 {
    } else {
    }
    t12881 = (t12591 * 0.0_f32);
    t12882 = (t12590 * 0.0_f32);
    t12883 = (t12882 + t12881);
    t12884 = (t12592 * 0.0_f32);
    t12885 = (t12883 + t12884);
    t12886 = !(t12885 > 9.999999747378752e-05_f32);
    if t12886 {
    } else {
    }
    t12911 = (t12612 * 0.0_f32);
    t12912 = (t12611 * 0.0_f32);
    t12913 = (t12912 + t12911);
    t12914 = (t12613 * 0.0_f32);
    t12915 = (t12913 + t12914);
    t12916 = !(t12915 > 9.999999747378752e-05_f32);
    if t12916 {
    } else {
    }
    t12941 = (t12633 * 0.0_f32);
    t12942 = (t12632 * 0.0_f32);
    t12943 = (t12942 + t12941);
    t12944 = (t12634 * 0.0_f32);
    t12945 = (t12943 + t12944);
    t12946 = !(t12945 > 9.999999747378752e-05_f32);
    if t12946 {
    } else {
    }
    t12971 = (t12654 * 0.0_f32);
    t12972 = (t12653 * 0.0_f32);
    t12973 = (t12972 + t12971);
    t12974 = (t12655 * 0.0_f32);
    t12975 = (t12973 + t12974);
    t12976 = !(t12975 > 9.999999747378752e-05_f32);
    if t12976 {
    } else {
    }
    t13001 = (t12675 * 0.0_f32);
    t13002 = (t12674 * 0.0_f32);
    t13003 = (t13002 + t13001);
    t13004 = (t12676 * 0.0_f32);
    t13005 = (t13003 + t13004);
    t13006 = !(t13005 > 9.999999747378752e-05_f32);
    if t13006 {
    } else {
    }
    t13031 = (t12696 * 0.0_f32);
    t13032 = (t12695 * 0.0_f32);
    t13033 = (t13032 + t13031);
    t13034 = (t12697 * 0.0_f32);
    t13035 = (t13033 + t13034);
    t13036 = !(t13035 > 9.999999747378752e-05_f32);
    if t13036 {
    } else {
    }
    t13061 = (t12717 * 0.0_f32);
    t13062 = (t12716 * 0.0_f32);
    t13063 = (t13062 + t13061);
    t13064 = (t12718 * 0.0_f32);
    t13065 = (t13063 + t13064);
    t13066 = !(t13065 > 9.999999747378752e-05_f32);
    if t13066 {
    } else {
    }
    t13091 = (t12738 * 0.0_f32);
    t13092 = (t12737 * 0.0_f32);
    t13093 = (t13092 + t13091);
    t13094 = (t12739 * 0.0_f32);
    t13095 = (t13093 + t13094);
    t13096 = !(t13095 > 9.999999747378752e-05_f32);
    if t13096 {
    } else {
    }
    t13121 = (t12759 * 0.0_f32);
    t13122 = (t12758 * 0.0_f32);
    t13123 = (t13122 + t13121);
    t13124 = (t12760 * 0.0_f32);
    t13125 = (t13123 + t13124);
    t13126 = !(t13125 > 9.999999747378752e-05_f32);
    if t13126 {
    } else {
    }
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 115,
        points: vec![
            [t12548, t12549, t12550],
            [t12506, t12507, t12508],
            [t12527, t12528, t12529],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 115,
        points: vec![
            [t12569, t12570, t12571],
            [t12506, t12507, t12508],
            [t12548, t12549, t12550],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 115,
        points: vec![
            [t12590, t12591, t12592],
            [t12506, t12507, t12508],
            [t12569, t12570, t12571],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 115,
        points: vec![
            [t12527, t12528, t12529],
            [t12506, t12507, t12508],
            [t12590, t12591, t12592],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 105,
        points: vec![
            [t12548, t12549, t12550],
            [t12527, t12528, t12529],
            [t12611, t12612, t12613],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 105,
        points: vec![
            [t12632, t12633, t12634],
            [t12548, t12549, t12550],
            [t12611, t12612, t12613],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 105,
        points: vec![
            [t12569, t12570, t12571],
            [t12548, t12549, t12550],
            [t12632, t12633, t12634],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 105,
        points: vec![
            [t12653, t12654, t12655],
            [t12569, t12570, t12571],
            [t12632, t12633, t12634],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 105,
        points: vec![
            [t12590, t12591, t12592],
            [t12569, t12570, t12571],
            [t12653, t12654, t12655],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 105,
        points: vec![
            [t12674, t12675, t12676],
            [t12590, t12591, t12592],
            [t12653, t12654, t12655],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 105,
        points: vec![
            [t12527, t12528, t12529],
            [t12590, t12591, t12592],
            [t12674, t12675, t12676],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 105,
        points: vec![
            [t12611, t12612, t12613],
            [t12527, t12528, t12529],
            [t12674, t12675, t12676],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 115,
        points: vec![
            [t12632, t12633, t12634],
            [t12611, t12612, t12613],
            [t12695, t12696, t12697],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 115,
        points: vec![
            [t12716, t12717, t12718],
            [t12632, t12633, t12634],
            [t12695, t12696, t12697],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 115,
        points: vec![
            [t12653, t12654, t12655],
            [t12632, t12633, t12634],
            [t12716, t12717, t12718],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 115,
        points: vec![
            [t12737, t12738, t12739],
            [t12653, t12654, t12655],
            [t12716, t12717, t12718],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 115,
        points: vec![
            [t12674, t12675, t12676],
            [t12653, t12654, t12655],
            [t12737, t12738, t12739],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 115,
        points: vec![
            [t12758, t12759, t12760],
            [t12674, t12675, t12676],
            [t12737, t12738, t12739],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 115,
        points: vec![
            [t12611, t12612, t12613],
            [t12674, t12675, t12676],
            [t12758, t12759, t12760],
        ],
    });
    out.push(Primitive {
        kind,
        shape: "triangle".into(),
        color: 115,
        points: vec![
            [t12695, t12696, t12697],
            [t12611, t12612, t12613],
            [t12758, t12759, t12760],
        ],
    });
    t13151 = (t12467 * 0.5_f32);
    t13152 = (t12468 * 0.5_f32);
    t13153 = (t12469 * 0.5_f32);
    t13154 = (t12498 * 0.15000000596046448_f32);
    t13155 = (t12499 * 0.15000000596046448_f32);
    t13156 = (t12495 * 0.15000000596046448_f32);
    t13157 = (t12488 * 0.5_f32);
    t13158 = (t12489 * 0.5_f32);
    t13159 = (t12490 * 0.5_f32);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 168,
        points: vec![
            [origin[0], t12471, origin[2]],
            [t13157, t13158, t13159],
            [t13154, t13155, t13156],
            [t13151, t13152, t13153],
        ],
    });
}

pub fn kind_26(
    kind: u8,
    terrain: &Terrain,
    origin: V3,
    axis: V3,
    water: f32,
    rng: &mut RandomState,
    out: &mut Vec<Primitive>,
) {
    let mut t13160: f32 = 0.0;
    let mut t13161: f32 = 0.0;
    let mut t13162: f32 = 0.0;
    let mut t13163: f32 = 0.0;
    let mut t13164: f32 = 0.0;
    let mut t13165: f32 = 0.0;
    let mut t13166: f32 = 0.0;
    let mut t13167: f32 = 0.0;
    let mut t13168: f32 = 0.0;
    let mut t13169: f32 = 0.0;
    let mut t13170: f32 = 0.0;
    let mut t13171: f32 = 0.0;
    let mut t13172: f32 = 0.0;
    let mut t13173: f32 = 0.0;
    let mut t13174: f32 = 0.0;
    let mut t13175: f32 = 0.0;
    let mut t13176: f32 = 0.0;
    let mut t13177: f32 = 0.0;
    let mut t13178: f32 = 0.0;
    let mut t13179: f32 = 0.0;
    let mut t13180: f32 = 0.0;
    let mut t13181: f32 = 0.0;
    let mut t13182: f32 = 0.0;
    let mut t13183: f32 = 0.0;
    let mut t13184: f32 = 0.0;
    let mut t13185: f32 = 0.0;
    let mut t13186: f32 = 0.0;
    let mut t13187: f32 = 0.0;
    let mut t13188: f32 = 0.0;
    let mut t13189: f32 = 0.0;
    let mut t13191: f32 = 0.0;
    let mut t13192: f32 = 0.0;
    let mut t13194: f32 = 0.0;
    let mut t13195: f32 = 0.0;
    let mut t13197: f32 = 0.0;
    let mut t13198: f32 = 0.0;
    let mut t13200: f32 = 0.0;
    let mut t13201: f32 = 0.0;
    let mut t13203: f32 = 0.0;
    let mut t13204: f32 = 0.0;
    let mut t13206: f32 = 0.0;
    let mut t13207: f32 = 0.0;
    let mut t13209: f32 = 0.0;
    let mut t13210: f32 = 0.0;
    let mut t13212: f32 = 0.0;
    let mut t13213: f32 = 0.0;
    let mut t13215: f32 = 0.0;
    let mut t13216: f32 = 0.0;
    let mut t13218: f32 = 0.0;
    let mut t13219: f32 = 0.0;
    let mut t13221: f32 = 0.0;
    let mut t13222: f32 = 0.0;
    let mut t13224: f32 = 0.0;
    let mut t13225: f32 = 0.0;
    let mut t13227: f32 = 0.0;
    let mut t13228: f32 = 0.0;
    let mut t13230: f32 = 0.0;
    let mut t13231: f32 = 0.0;
    let mut t13233: f32 = 0.0;
    let mut t13234: f32 = 0.0;
    let mut t13236: f32 = 0.0;
    let mut t13237: f32 = 0.0;
    let mut t13239: f32 = 0.0;
    let mut t13240: f32 = 0.0;
    let mut t13242: f32 = 0.0;
    let mut t13243: f32 = 0.0;
    let mut t13245: f32 = 0.0;
    let mut t13246: f32 = 0.0;
    let mut t13248: f32 = 0.0;
    let mut t13249: f32 = 0.0;
    let mut t13251: f32 = 0.0;
    let mut t13252: f32 = 0.0;
    let mut t13254: f32 = 0.0;
    let mut t13255: f32 = 0.0;
    let mut t13257: f32 = 0.0;
    let mut t13258: f32 = 0.0;
    let mut t13260: f32 = 0.0;
    let mut t13261: f32 = 0.0;
    let mut t13263: f32 = 0.0;
    let mut t13264: f32 = 0.0;
    let mut t13266: f32 = 0.0;
    let mut t13267: f32 = 0.0;
    let mut t13269: f32 = 0.0;
    let mut t13270: f32 = 0.0;
    let mut t13272: f32 = 0.0;
    let mut t13273: f32 = 0.0;
    let mut t13275: f32 = 0.0;
    let mut t13276: f32 = 0.0;
    let mut t13278: f32 = 0.0;
    let mut t13279: f32 = 0.0;
    let mut t13281: f32 = 0.0;
    let mut t13282: f32 = 0.0;
    let mut t13284: f32 = 0.0;
    let mut t13285: f32 = 0.0;
    let mut t13287: f32 = 0.0;
    let mut t13288: f32 = 0.0;
    let mut t13290: f32 = 0.0;
    let mut t13291: f32 = 0.0;
    let mut t13293: f32 = 0.0;
    let mut t13294: f32 = 0.0;
    let mut t13296: f32 = 0.0;
    let mut t13297: f32 = 0.0;
    let mut t13299: f32 = 0.0;
    let mut t13300: f32 = 0.0;
    let mut t13302: f32 = 0.0;
    let mut t13303: f32 = 0.0;
    let mut t13305: f32 = 0.0;
    let mut t13306: f32 = 0.0;
    let mut t13308: f32 = 0.0;
    let mut t13309: f32 = 0.0;
    let mut t13311: f32 = 0.0;
    let mut t13312: f32 = 0.0;
    let mut t13314: f32 = 0.0;
    let mut t13315: f32 = 0.0;
    let mut t13317: f32 = 0.0;
    let mut t13318: f32 = 0.0;
    let mut t13320: f32 = 0.0;
    let mut t13321: f32 = 0.0;
    let mut t13323: f32 = 0.0;
    let mut t13324: f32 = 0.0;
    let mut t13326: f32 = 0.0;
    let mut t13327: f32 = 0.0;
    let mut t13329: f32 = 0.0;
    let mut t13330: f32 = 0.0;
    let mut t13332: f32 = 0.0;
    let mut t13333: f32 = 0.0;
    let mut t13334: f32 = 0.0;
    let mut t13335: f32 = 0.0;
    let mut t13336: f32 = 0.0;
    let mut t13337: f32 = 0.0;
    let mut t13338: f32 = 0.0;
    let mut t13339: f32 = 0.0;
    let mut t13340: f32 = 0.0;
    let mut t13341: f32 = 0.0;
    let mut t13342: bool = false;
    let mut t13367: f32 = 0.0;
    let mut t13368: f32 = 0.0;
    let mut t13369: f32 = 0.0;
    let mut t13370: f32 = 0.0;
    let mut t13371: f32 = 0.0;
    let mut t13372: f32 = 0.0;
    let mut t13373: f32 = 0.0;
    let mut t13374: f32 = 0.0;
    let mut t13375: f32 = 0.0;
    let mut t13376: bool = false;
    let mut t13401: f32 = 0.0;
    let mut t13402: f32 = 0.0;
    let mut t13403: f32 = 0.0;
    let mut t13404: f32 = 0.0;
    let mut t13405: f32 = 0.0;
    let mut t13406: f32 = 0.0;
    let mut t13407: f32 = 0.0;
    let mut t13408: f32 = 0.0;
    let mut t13409: f32 = 0.0;
    let mut t13410: bool = false;
    let mut t13435: f32 = 0.0;
    let mut t13436: f32 = 0.0;
    let mut t13437: f32 = 0.0;
    let mut t13438: f32 = 0.0;
    let mut t13439: f32 = 0.0;
    let mut t13440: f32 = 0.0;
    let mut t13441: f32 = 0.0;
    let mut t13442: f32 = 0.0;
    let mut t13443: f32 = 0.0;
    let mut t13444: bool = false;
    let mut t13469: f32 = 0.0;
    let mut t13470: f32 = 0.0;
    let mut t13471: f32 = 0.0;
    let mut t13472: f32 = 0.0;
    let mut t13473: f32 = 0.0;
    let mut t13474: f32 = 0.0;
    let mut t13475: f32 = 0.0;
    let mut t13476: f32 = 0.0;
    let mut t13477: f32 = 0.0;
    let mut t13478: bool = false;
    let mut t13503: f32 = 0.0;
    let mut t13504: f32 = 0.0;
    let mut t13505: f32 = 0.0;
    let mut t13506: f32 = 0.0;
    let mut t13507: f32 = 0.0;
    let mut t13508: f32 = 0.0;
    let mut t13509: f32 = 0.0;
    let mut t13510: f32 = 0.0;
    let mut t13511: f32 = 0.0;
    let mut t13512: bool = false;
    let mut t13537: f32 = 0.0;
    let mut t13538: f32 = 0.0;
    let mut t13539: f32 = 0.0;
    let mut t13540: f32 = 0.0;
    let mut t13541: f32 = 0.0;
    let mut t13542: f32 = 0.0;
    let mut t13543: f32 = 0.0;
    let mut t13544: f32 = 0.0;
    let mut t13545: f32 = 0.0;
    let mut t13546: bool = false;
    let mut t13571: f32 = 0.0;
    let mut t13572: f32 = 0.0;
    let mut t13573: f32 = 0.0;
    let mut t13574: f32 = 0.0;
    let mut t13575: f32 = 0.0;
    let mut t13576: f32 = 0.0;
    let mut t13577: f32 = 0.0;
    let mut t13578: f32 = 0.0;
    let mut t13579: f32 = 0.0;
    let mut t13580: bool = false;
    let mut t13605: f32 = 0.0;
    let mut t13606: f32 = 0.0;
    let mut t13607: f32 = 0.0;
    let mut t13608: f32 = 0.0;
    let mut t13609: f32 = 0.0;
    let mut t13610: f32 = 0.0;
    let mut t13611: f32 = 0.0;
    let mut t13612: f32 = 0.0;
    let mut t13613: f32 = 0.0;
    let mut t13614: bool = false;
    let mut t13639: f32 = 0.0;
    let mut t13640: f32 = 0.0;
    let mut t13641: f32 = 0.0;
    let mut t13642: f32 = 0.0;
    let mut t13643: f32 = 0.0;
    let mut t13644: f32 = 0.0;
    let mut t13645: f32 = 0.0;
    let mut t13646: f32 = 0.0;
    let mut t13647: f32 = 0.0;
    let mut t13648: bool = false;
    let mut t13673: f32 = 0.0;
    let mut t13674: f32 = 0.0;
    let mut t13675: f32 = 0.0;
    let mut t13676: f32 = 0.0;
    let mut t13677: f32 = 0.0;
    let mut t13678: f32 = 0.0;
    let mut t13679: f32 = 0.0;
    let mut t13680: f32 = 0.0;
    let mut t13681: f32 = 0.0;
    let mut t13682: bool = false;
    let mut t13707: f32 = 0.0;
    let mut t13708: f32 = 0.0;
    let mut t13709: f32 = 0.0;
    let mut t13710: f32 = 0.0;
    let mut t13711: f32 = 0.0;
    let mut t13712: f32 = 0.0;
    let mut t13713: f32 = 0.0;
    let mut t13714: f32 = 0.0;
    let mut t13715: f32 = 0.0;
    let mut t13716: bool = false;
    let mut t13741: f32 = 0.0;
    let mut t13742: f32 = 0.0;
    let mut t13743: f32 = 0.0;
    let mut t13744: f32 = 0.0;
    let mut t13745: f32 = 0.0;
    let mut t13746: f32 = 0.0;
    let mut t13747: f32 = 0.0;
    let mut t13748: f32 = 0.0;
    let mut t13749: f32 = 0.0;
    let mut t13750: f32 = 0.0;
    let mut t13751: f32 = 0.0;
    let mut t13752: f32 = 0.0;
    let mut t13753: f32 = 0.0;
    let mut t13754: f32 = 0.0;
    let mut t13755: f32 = 0.0;
    let mut t13756: f32 = 0.0;
    let mut t13757: f32 = 0.0;
    let mut t13758: f32 = 0.0;
    let mut t13759: f32 = 0.0;
    let mut t13760: f32 = 0.0;
    let mut t13761: f32 = 0.0;
    let mut t13762: f32 = 0.0;
    let mut t13763: f32 = 0.0;
    let mut t13764: f32 = 0.0;
    let mut t13765: f32 = 0.0;
    let mut t13766: f32 = 0.0;
    let mut t13767: f32 = 0.0;
    let mut t13768: f32 = 0.0;
    let mut t13769: f32 = 0.0;
    let mut t13770: f32 = 0.0;
    let mut t13771: f32 = 0.0;
    let mut t13772: f32 = 0.0;
    let mut t13773: f32 = 0.0;
    let mut t13774: f32 = 0.0;
    let mut t13775: f32 = 0.0;
    let mut t13776: f32 = 0.0;
    let mut t13777: f32 = 0.0;
    let mut t13778: f32 = 0.0;
    let mut t13779: f32 = 0.0;
    let mut t13780: f32 = 0.0;
    let mut t13781: f32 = 0.0;
    let mut t13782: f32 = 0.0;
    let mut t13783: f32 = 0.0;
    let mut t13784: f32 = 0.0;
    let mut t13785: f32 = 0.0;
    let mut t13786: f32 = 0.0;
    let mut t13787: f32 = 0.0;
    let mut t13788: f32 = 0.0;
    let mut t13789: f32 = 0.0;
    let mut t13790: f32 = 0.0;
    let mut t13791: f32 = 0.0;
    let mut t13792: f32 = 0.0;
    let mut t13793: f32 = 0.0;
    let mut t13794: f32 = 0.0;
    let mut t13795: f32 = 0.0;
    let mut t13796: f32 = 0.0;
    let mut t13797: f32 = 0.0;
    let mut t13798: f32 = 0.0;
    let mut t13799: f32 = 0.0;
    let mut t13800: f32 = 0.0;
    let mut t13801: f32 = 0.0;
    let mut t13802: f32 = 0.0;
    let mut t13803: f32 = 0.0;
    let mut t13804: f32 = 0.0;
    let mut t13805: f32 = 0.0;
    let mut t13806: f32 = 0.0;
    let mut t13807: f32 = 0.0;
    let mut t13808: f32 = 0.0;
    let mut t13809: f32 = 0.0;
    let mut t13810: f32 = 0.0;
    let mut t13811: f32 = 0.0;
    let mut t13812: f32 = 0.0;
    t13160 = terrain.height(origin[0], origin[2]);
    t13161 = (axis[0] * 1.0_f32);
    t13162 = (axis[1] * 0.0_f32);
    t13163 = (0.0_f32 * axis[0]);
    t13164 = (0.0_f32 * axis[1]);
    t13165 = (t13162 - t13161);
    t13166 = (axis[2] * 1.0_f32);
    t13167 = (axis[2] * 0.0_f32);
    t13168 = (t13166 - t13164);
    t13169 = (t13163 - t13167);
    t13170 = (t13168 * t13168);
    t13171 = (t13169 * t13169);
    t13172 = (t13171 + t13170);
    t13173 = (t13165 * t13165);
    t13174 = (t13172 + t13173);
    t13175 = sqrt(t13174);
    t13176 = (t13175 + 0.0010000000474974513_f32);
    t13177 = (t13168 / t13176);
    t13178 = (t13169 / t13176);
    t13179 = (t13165 / t13176);
    t13180 = (t13178 * axis[0]);
    t13181 = (t13177 * axis[1]);
    t13182 = (t13177 * axis[2]);
    t13183 = (t13178 * axis[2]);
    t13184 = (t13180 - t13181);
    t13185 = (t13179 * axis[1]);
    t13186 = (t13179 * axis[0]);
    t13187 = (t13185 - t13183);
    t13188 = (t13182 - t13186);
    t13189 = (axis[0] * 0.800000011920929_f32);
    t13191 = (axis[2] * 0.800000011920929_f32);
    t13192 = (t13177 * 0.15000000596046448_f32);
    t13194 = (t13179 * 0.15000000596046448_f32);
    t13195 = (t13192 + origin[0]);
    t13197 = (t13194 + origin[2]);
    t13198 = (t13189 + t13195);
    t13200 = (t13191 + t13197);
    t13201 = (axis[0] * 0.800000011920929_f32);
    t13203 = (axis[2] * 0.800000011920929_f32);
    t13204 = (t13177 * 0.15000000596046448_f32);
    t13206 = (t13179 * 0.15000000596046448_f32);
    t13207 = (t13204 + origin[0]);
    t13209 = (t13206 + origin[2]);
    t13210 = (t13207 - t13201);
    t13212 = (t13209 - t13203);
    t13213 = (axis[0] * 0.800000011920929_f32);
    t13215 = (axis[2] * 0.800000011920929_f32);
    t13216 = (t13177 * 0.15000000596046448_f32);
    t13218 = (t13179 * 0.15000000596046448_f32);
    t13219 = (origin[0] - t13216);
    t13221 = (origin[2] - t13218);
    t13222 = (t13213 + t13219);
    t13224 = (t13215 + t13221);
    t13225 = (axis[0] * 0.800000011920929_f32);
    t13227 = (axis[2] * 0.800000011920929_f32);
    t13228 = (t13177 * 0.15000000596046448_f32);
    t13230 = (t13179 * 0.15000000596046448_f32);
    t13231 = (origin[0] - t13228);
    t13233 = (origin[2] - t13230);
    t13234 = (t13231 - t13225);
    t13236 = (t13233 - t13227);
    t13237 = (axis[0] * 0.800000011920929_f32);
    t13239 = (axis[2] * 0.800000011920929_f32);
    t13240 = (t13177 * 0.4000000059604645_f32);
    t13242 = (t13179 * 0.4000000059604645_f32);
    t13243 = (t13240 + origin[0]);
    t13245 = (t13242 + origin[2]);
    t13246 = (t13237 + t13243);
    t13248 = (t13239 + t13245);
    t13249 = (axis[0] * 0.800000011920929_f32);
    t13251 = (axis[2] * 0.800000011920929_f32);
    t13252 = (t13177 * 0.4000000059604645_f32);
    t13254 = (t13179 * 0.4000000059604645_f32);
    t13255 = (origin[0] - t13252);
    t13257 = (origin[2] - t13254);
    t13258 = (t13249 + t13255);
    t13260 = (t13251 + t13257);
    t13261 = (axis[0] * 0.6000000238418579_f32);
    t13263 = (axis[2] * 0.6000000238418579_f32);
    t13264 = (t13177 * 0.4000000059604645_f32);
    t13266 = (t13179 * 0.4000000059604645_f32);
    t13267 = (t13264 + origin[0]);
    t13269 = (t13266 + origin[2]);
    t13270 = (t13261 + t13267);
    t13272 = (t13263 + t13269);
    t13273 = (axis[0] * 0.6000000238418579_f32);
    t13275 = (axis[2] * 0.6000000238418579_f32);
    t13276 = (t13177 * 0.4000000059604645_f32);
    t13278 = (t13179 * 0.4000000059604645_f32);
    t13279 = (origin[0] - t13276);
    t13281 = (origin[2] - t13278);
    t13282 = (t13273 + t13279);
    t13284 = (t13275 + t13281);
    t13285 = (axis[0] * 0.800000011920929_f32);
    t13287 = (axis[2] * 0.800000011920929_f32);
    t13288 = (t13177 * 0.4000000059604645_f32);
    t13290 = (t13179 * 0.4000000059604645_f32);
    t13291 = (t13288 + origin[0]);
    t13293 = (t13290 + origin[2]);
    t13294 = (t13291 - t13285);
    t13296 = (t13293 - t13287);
    t13297 = (axis[0] * 0.800000011920929_f32);
    t13299 = (axis[2] * 0.800000011920929_f32);
    t13300 = (t13177 * 0.4000000059604645_f32);
    t13302 = (t13179 * 0.4000000059604645_f32);
    t13303 = (origin[0] - t13300);
    t13305 = (origin[2] - t13302);
    t13306 = (t13303 - t13297);
    t13308 = (t13305 - t13299);
    t13309 = (axis[0] * 0.6000000238418579_f32);
    t13311 = (axis[2] * 0.6000000238418579_f32);
    t13312 = (t13177 * 0.4000000059604645_f32);
    t13314 = (t13179 * 0.4000000059604645_f32);
    t13315 = (t13312 + origin[0]);
    t13317 = (t13314 + origin[2]);
    t13318 = (t13315 - t13309);
    t13320 = (t13317 - t13311);
    t13321 = (axis[0] * 0.6000000238418579_f32);
    t13323 = (axis[2] * 0.6000000238418579_f32);
    t13324 = (t13177 * 0.4000000059604645_f32);
    t13326 = (t13179 * 0.4000000059604645_f32);
    t13327 = (origin[0] - t13324);
    t13329 = (origin[2] - t13326);
    t13330 = (t13327 - t13321);
    t13332 = (t13329 - t13323);
    t13333 = terrain.height(t13198, t13200);
    t13334 = (t13198 - 0.0_f32);
    t13335 = (t13333 - 0.0_f32);
    t13336 = (t13200 - 0.0_f32);
    t13337 = (t13335 * 0.0_f32);
    t13338 = (t13334 * 0.0_f32);
    t13339 = (t13337 + t13338);
    t13340 = (t13336 * 0.0_f32);
    t13341 = (t13339 + t13340);
    t13342 = !(t13341 > 9.999999747378752e-05_f32);
    if t13342 {
    } else {
    }
    t13367 = terrain.height(t13210, t13212);
    t13368 = (t13210 - 0.0_f32);
    t13369 = (t13367 - 0.0_f32);
    t13370 = (t13212 - 0.0_f32);
    t13371 = (t13369 * 0.0_f32);
    t13372 = (t13368 * 0.0_f32);
    t13373 = (t13371 + t13372);
    t13374 = (t13370 * 0.0_f32);
    t13375 = (t13373 + t13374);
    t13376 = !(t13375 > 9.999999747378752e-05_f32);
    if t13376 {
    } else {
    }
    t13401 = terrain.height(t13222, t13224);
    t13402 = (t13222 - 0.0_f32);
    t13403 = (t13401 - 0.0_f32);
    t13404 = (t13224 - 0.0_f32);
    t13405 = (t13403 * 0.0_f32);
    t13406 = (t13402 * 0.0_f32);
    t13407 = (t13405 + t13406);
    t13408 = (t13404 * 0.0_f32);
    t13409 = (t13407 + t13408);
    t13410 = !(t13409 > 9.999999747378752e-05_f32);
    if t13410 {
    } else {
    }
    t13435 = terrain.height(t13234, t13236);
    t13436 = (t13234 - 0.0_f32);
    t13437 = (t13435 - 0.0_f32);
    t13438 = (t13236 - 0.0_f32);
    t13439 = (t13437 * 0.0_f32);
    t13440 = (t13436 * 0.0_f32);
    t13441 = (t13439 + t13440);
    t13442 = (t13438 * 0.0_f32);
    t13443 = (t13441 + t13442);
    t13444 = !(t13443 > 9.999999747378752e-05_f32);
    if t13444 {
    } else {
    }
    t13469 = terrain.height(t13246, t13248);
    t13470 = (t13246 - 0.0_f32);
    t13471 = (t13469 - 0.0_f32);
    t13472 = (t13248 - 0.0_f32);
    t13473 = (t13471 * 0.0_f32);
    t13474 = (t13470 * 0.0_f32);
    t13475 = (t13473 + t13474);
    t13476 = (t13472 * 0.0_f32);
    t13477 = (t13475 + t13476);
    t13478 = !(t13477 > 9.999999747378752e-05_f32);
    if t13478 {
    } else {
    }
    t13503 = terrain.height(t13258, t13260);
    t13504 = (t13258 - 0.0_f32);
    t13505 = (t13503 - 0.0_f32);
    t13506 = (t13260 - 0.0_f32);
    t13507 = (t13505 * 0.0_f32);
    t13508 = (t13504 * 0.0_f32);
    t13509 = (t13507 + t13508);
    t13510 = (t13506 * 0.0_f32);
    t13511 = (t13509 + t13510);
    t13512 = !(t13511 > 9.999999747378752e-05_f32);
    if t13512 {
    } else {
    }
    t13537 = terrain.height(t13270, t13272);
    t13538 = (t13270 - 0.0_f32);
    t13539 = (t13537 - 0.0_f32);
    t13540 = (t13272 - 0.0_f32);
    t13541 = (t13539 * 0.0_f32);
    t13542 = (t13538 * 0.0_f32);
    t13543 = (t13541 + t13542);
    t13544 = (t13540 * 0.0_f32);
    t13545 = (t13543 + t13544);
    t13546 = !(t13545 > 9.999999747378752e-05_f32);
    if t13546 {
    } else {
    }
    t13571 = terrain.height(t13282, t13284);
    t13572 = (t13282 - 0.0_f32);
    t13573 = (t13571 - 0.0_f32);
    t13574 = (t13284 - 0.0_f32);
    t13575 = (t13573 * 0.0_f32);
    t13576 = (t13572 * 0.0_f32);
    t13577 = (t13575 + t13576);
    t13578 = (t13574 * 0.0_f32);
    t13579 = (t13577 + t13578);
    t13580 = !(t13579 > 9.999999747378752e-05_f32);
    if t13580 {
    } else {
    }
    t13605 = terrain.height(t13294, t13296);
    t13606 = (t13294 - 0.0_f32);
    t13607 = (t13605 - 0.0_f32);
    t13608 = (t13296 - 0.0_f32);
    t13609 = (t13607 * 0.0_f32);
    t13610 = (t13606 * 0.0_f32);
    t13611 = (t13609 + t13610);
    t13612 = (t13608 * 0.0_f32);
    t13613 = (t13611 + t13612);
    t13614 = !(t13613 > 9.999999747378752e-05_f32);
    if t13614 {
    } else {
    }
    t13639 = terrain.height(t13306, t13308);
    t13640 = (t13306 - 0.0_f32);
    t13641 = (t13639 - 0.0_f32);
    t13642 = (t13308 - 0.0_f32);
    t13643 = (t13641 * 0.0_f32);
    t13644 = (t13640 * 0.0_f32);
    t13645 = (t13643 + t13644);
    t13646 = (t13642 * 0.0_f32);
    t13647 = (t13645 + t13646);
    t13648 = !(t13647 > 9.999999747378752e-05_f32);
    if t13648 {
    } else {
    }
    t13673 = terrain.height(t13318, t13320);
    t13674 = (t13318 - 0.0_f32);
    t13675 = (t13673 - 0.0_f32);
    t13676 = (t13320 - 0.0_f32);
    t13677 = (t13675 * 0.0_f32);
    t13678 = (t13674 * 0.0_f32);
    t13679 = (t13677 + t13678);
    t13680 = (t13676 * 0.0_f32);
    t13681 = (t13679 + t13680);
    t13682 = !(t13681 > 9.999999747378752e-05_f32);
    if t13682 {
    } else {
    }
    t13707 = terrain.height(t13330, t13332);
    t13708 = (t13330 - 0.0_f32);
    t13709 = (t13707 - 0.0_f32);
    t13710 = (t13332 - 0.0_f32);
    t13711 = (t13709 * 0.0_f32);
    t13712 = (t13708 * 0.0_f32);
    t13713 = (t13711 + t13712);
    t13714 = (t13710 * 0.0_f32);
    t13715 = (t13713 + t13714);
    t13716 = !(t13715 > 9.999999747378752e-05_f32);
    if t13716 {
    } else {
    }
    t13741 = (axis[0] * 0.20000000298023224_f32);
    t13742 = (axis[1] * 0.20000000298023224_f32);
    t13743 = (axis[2] * 0.20000000298023224_f32);
    t13744 = (t13187 * 3.0_f32);
    t13745 = (t13188 * 3.0_f32);
    t13746 = (t13184 * 3.0_f32);
    t13747 = (t13177 * 0.20000000298023224_f32);
    t13748 = (t13178 * 0.20000000298023224_f32);
    t13749 = (t13179 * 0.20000000298023224_f32);
    t13750 = (t13187 * 2.0_f32);
    t13751 = (t13188 * 2.0_f32);
    t13752 = (t13184 * 2.0_f32);
    t13753 = (t13750 + origin[0]);
    t13754 = (t13751 + t13160);
    t13755 = (t13752 + origin[2]);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 164,
        points: vec![
            [t13753, t13754, t13755],
            [t13747, t13748, t13749],
            [t13744, t13745, t13746],
            [t13741, t13742, t13743],
        ],
    });
    t13756 = (axis[0] * 0.800000011920929_f32);
    t13757 = (axis[1] * 0.800000011920929_f32);
    t13758 = (axis[2] * 0.800000011920929_f32);
    t13759 = (t13187 * 0.10000000149011612_f32);
    t13760 = (t13188 * 0.10000000149011612_f32);
    t13761 = (t13184 * 0.10000000149011612_f32);
    t13762 = (t13177 * 0.10000000149011612_f32);
    t13763 = (t13178 * 0.10000000149011612_f32);
    t13764 = (t13179 * 0.10000000149011612_f32);
    t13765 = (t13187 * 5.079999923706055_f32);
    t13766 = (t13188 * 5.079999923706055_f32);
    t13767 = (t13184 * 5.079999923706055_f32);
    t13768 = (t13765 + origin[0]);
    t13769 = (t13766 + t13160);
    t13770 = (t13767 + origin[2]);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 164,
        points: vec![
            [t13768, t13769, t13770],
            [t13762, t13763, t13764],
            [t13759, t13760, t13761],
            [t13756, t13757, t13758],
        ],
    });
    t13771 = (axis[0] * 0.05000000074505806_f32);
    t13772 = (axis[1] * 0.05000000074505806_f32);
    t13773 = (axis[2] * 0.05000000074505806_f32);
    t13774 = (t13187 * 0.05000000074505806_f32);
    t13775 = (t13188 * 0.05000000074505806_f32);
    t13776 = (t13184 * 0.05000000074505806_f32);
    t13777 = (t13177 * 0.4000000059604645_f32);
    t13778 = (t13178 * 0.4000000059604645_f32);
    t13779 = (t13179 * 0.4000000059604645_f32);
    t13780 = (axis[0] * 0.75_f32);
    t13781 = (axis[1] * 0.75_f32);
    t13782 = (axis[2] * 0.75_f32);
    t13783 = (t13187 * 5.03000020980835_f32);
    t13784 = (t13188 * 5.03000020980835_f32);
    t13785 = (t13184 * 5.03000020980835_f32);
    t13786 = (t13783 + origin[0]);
    t13787 = (t13784 + t13160);
    t13788 = (t13785 + origin[2]);
    t13789 = (t13780 + t13786);
    t13790 = (t13781 + t13787);
    t13791 = (t13782 + t13788);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 164,
        points: vec![
            [t13789, t13790, t13791],
            [t13777, t13778, t13779],
            [t13774, t13775, t13776],
            [t13771, t13772, t13773],
        ],
    });
    t13792 = (axis[0] * 0.05000000074505806_f32);
    t13793 = (axis[1] * 0.05000000074505806_f32);
    t13794 = (axis[2] * 0.05000000074505806_f32);
    t13795 = (t13187 * 0.05000000074505806_f32);
    t13796 = (t13188 * 0.05000000074505806_f32);
    t13797 = (t13184 * 0.05000000074505806_f32);
    t13798 = (t13177 * 0.4000000059604645_f32);
    t13799 = (t13178 * 0.4000000059604645_f32);
    t13800 = (t13179 * 0.4000000059604645_f32);
    t13801 = (axis[0] * 0.75_f32);
    t13802 = (axis[1] * 0.75_f32);
    t13803 = (axis[2] * 0.75_f32);
    t13804 = (t13187 * 5.03000020980835_f32);
    t13805 = (t13188 * 5.03000020980835_f32);
    t13806 = (t13184 * 5.03000020980835_f32);
    t13807 = (t13804 + origin[0]);
    t13808 = (t13805 + t13160);
    t13809 = (t13806 + origin[2]);
    t13810 = (t13807 - t13801);
    t13811 = (t13808 - t13802);
    t13812 = (t13809 - t13803);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 164,
        points: vec![
            [t13810, t13811, t13812],
            [t13798, t13799, t13800],
            [t13795, t13796, t13797],
            [t13792, t13793, t13794],
        ],
    });
}

pub fn kind_27(
    kind: u8,
    terrain: &Terrain,
    origin: V3,
    axis: V3,
    water: f32,
    rng: &mut RandomState,
    out: &mut Vec<Primitive>,
) {
    let mut t13813: f32 = 0.0;
    let mut t13814: f32 = 0.0;
    let mut t13815: f32 = 0.0;
    let mut t13816: f32 = 0.0;
    let mut t13817: f32 = 0.0;
    let mut t13818: f32 = 0.0;
    let mut t13819: f32 = 0.0;
    let mut t13820: f32 = 0.0;
    let mut t13821: f32 = 0.0;
    let mut t13822: f32 = 0.0;
    let mut t13823: f32 = 0.0;
    let mut t13824: f32 = 0.0;
    let mut t13825: f32 = 0.0;
    let mut t13826: f32 = 0.0;
    let mut t13827: f32 = 0.0;
    let mut t13828: f32 = 0.0;
    let mut t13829: f32 = 0.0;
    let mut t13830: f32 = 0.0;
    let mut t13831: f32 = 0.0;
    let mut t13832: f32 = 0.0;
    let mut t13833: f32 = 0.0;
    let mut t13834: f32 = 0.0;
    let mut t13835: f32 = 0.0;
    let mut t13836: f32 = 0.0;
    let mut t13837: f32 = 0.0;
    let mut t13838: f32 = 0.0;
    let mut t13839: f32 = 0.0;
    let mut t13840: f32 = 0.0;
    let mut t13841: f32 = 0.0;
    let mut t13842: f32 = 0.0;
    let mut t13843: f32 = 0.0;
    let mut t13844: f32 = 0.0;
    let mut t13845: f32 = 0.0;
    let mut t13846: f32 = 0.0;
    let mut t13847: f32 = 0.0;
    let mut t13848: f32 = 0.0;
    let mut t13849: f32 = 0.0;
    let mut t13850: f32 = 0.0;
    let mut t13851: f32 = 0.0;
    let mut t13852: f32 = 0.0;
    let mut t13853: f32 = 0.0;
    let mut t13876: f32 = 0.0;
    let mut t13877: f32 = 0.0;
    let mut t13878: f32 = 0.0;
    let mut t13879: f32 = 0.0;
    let mut t13880: f32 = 0.0;
    let mut t13881: f32 = 0.0;
    let mut t13882: f32 = 0.0;
    let mut t13883: f32 = 0.0;
    let mut t13884: f32 = 0.0;
    let mut t13885: f32 = 0.0;
    let mut t13854: f32 = 0.0;
    let mut t13855: f32 = 0.0;
    let mut t13856: f32 = 0.0;
    let mut t13857: f32 = 0.0;
    let mut t13858: f32 = 0.0;
    let mut t13859: f32 = 0.0;
    let mut t13860: f32 = 0.0;
    let mut t13861: f32 = 0.0;
    let mut t13862: f32 = 0.0;
    let mut t13863: f32 = 0.0;
    let mut t13864: f32 = 0.0;
    let mut t13865: f32 = 0.0;
    let mut t13866: f32 = 0.0;
    let mut t13867: f32 = 0.0;
    let mut t13868: f32 = 0.0;
    let mut t13869: f32 = 0.0;
    let mut t13870: f32 = 0.0;
    let mut t13871: f32 = 0.0;
    let mut t13872: f32 = 0.0;
    let mut t13873: f32 = 0.0;
    let mut t13874: f32 = 0.0;
    t13813 = terrain.height(origin[0], origin[2]);
    t13814 = (axis[0] * 1.0_f32);
    t13815 = (axis[1] * 0.0_f32);
    t13816 = (0.0_f32 * axis[0]);
    t13817 = (0.0_f32 * axis[1]);
    t13818 = (t13815 - t13814);
    t13819 = (axis[2] * 1.0_f32);
    t13820 = (axis[2] * 0.0_f32);
    t13821 = (t13819 - t13817);
    t13822 = (t13816 - t13820);
    t13823 = (t13821 * t13821);
    t13824 = (t13822 * t13822);
    t13825 = (t13824 + t13823);
    t13826 = (t13818 * t13818);
    t13827 = (t13825 + t13826);
    t13828 = sqrt(t13827);
    t13829 = (t13828 + 0.0010000000474974513_f32);
    t13830 = (t13821 / t13829);
    t13831 = (t13822 / t13829);
    t13832 = (t13818 / t13829);
    t13833 = (t13831 * axis[0]);
    t13834 = (t13830 * axis[1]);
    t13835 = (t13830 * axis[2]);
    t13836 = (t13831 * axis[2]);
    t13837 = (t13833 - t13834);
    t13838 = (t13832 * axis[1]);
    t13839 = (t13832 * axis[0]);
    t13840 = (t13838 - t13836);
    t13841 = (t13835 - t13839);
    t13842 = (t13813 * 0.5_f32);
    t13843 = (axis[0] * 6.0_f32);
    t13844 = (axis[1] * 6.0_f32);
    t13845 = (axis[2] * 6.0_f32);
    t13846 = (t13840 * t13842);
    t13847 = (t13841 * t13842);
    t13848 = (t13837 * t13842);
    t13849 = (t13830 * 6.0_f32);
    t13850 = (t13831 * 6.0_f32);
    t13851 = (t13832 * 6.0_f32);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 144,
        points: vec![
            [origin[0], t13842, origin[2]],
            [t13849, t13850, t13851],
            [t13846, t13847, t13848],
            [t13843, t13844, t13845],
        ],
    });
    t13852 = (t13813 + 10.0_f32);
    t13853 = t13813;
    while (t13852 > t13853) {
        t13854 = (axis[0] * 6.0_f32);
        t13855 = (axis[1] * 6.0_f32);
        t13856 = (axis[2] * 6.0_f32);
        t13857 = (t13840 * 0.6000000238418579_f32);
        t13858 = (t13841 * 0.6000000238418579_f32);
        t13859 = (t13837 * 0.6000000238418579_f32);
        t13860 = (t13830 * 6.0_f32);
        t13861 = (t13831 * 6.0_f32);
        t13862 = (t13832 * 6.0_f32);
        t13863 = (t13853 + 0.6000000238418579_f32);
        out.push(Primitive {
            kind,
            shape: "box".into(),
            color: 144,
            points: vec![
                [origin[0], t13863, origin[2]],
                [t13860, t13861, t13862],
                [t13857, t13858, t13859],
                [t13854, t13855, t13856],
            ],
        });
        t13864 = (axis[0] * 6.0_f32);
        t13865 = (axis[1] * 6.0_f32);
        t13866 = (axis[2] * 6.0_f32);
        t13867 = (t13840 * 0.699999988079071_f32);
        t13868 = (t13841 * 0.699999988079071_f32);
        t13869 = (t13837 * 0.699999988079071_f32);
        t13870 = (t13830 * 6.0_f32);
        t13871 = (t13831 * 6.0_f32);
        t13872 = (t13832 * 6.0_f32);
        t13873 = (t13853 + 1.899999976158142_f32);
        out.push(Primitive {
            kind,
            shape: "box".into(),
            color: 184,
            points: vec![
                [origin[0], t13873, origin[2]],
                [t13870, t13871, t13872],
                [t13867, t13868, t13869],
                [t13864, t13865, t13866],
            ],
        });
        t13874 = (t13853 + 2.5999999046325684_f32);
        t13853 = t13874;
    }
    t13876 = (axis[0] * 6.0_f32);
    t13877 = (axis[1] * 6.0_f32);
    t13878 = (axis[2] * 6.0_f32);
    t13879 = (t13840 * 0.6000000238418579_f32);
    t13880 = (t13841 * 0.6000000238418579_f32);
    t13881 = (t13837 * 0.6000000238418579_f32);
    t13882 = (t13830 * 6.0_f32);
    t13883 = (t13831 * 6.0_f32);
    t13884 = (t13832 * 6.0_f32);
    t13885 = (t13853 + 0.6000000238418579_f32);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 144,
        points: vec![
            [origin[0], t13885, origin[2]],
            [t13882, t13883, t13884],
            [t13879, t13880, t13881],
            [t13876, t13877, t13878],
        ],
    });
}

pub fn kind_28(
    kind: u8,
    terrain: &Terrain,
    origin: V3,
    axis: V3,
    water: f32,
    rng: &mut RandomState,
    out: &mut Vec<Primitive>,
) {
    let mut t13886: f32 = 0.0;
    let mut t13887: f32 = 0.0;
    let mut t13888: f32 = 0.0;
    let mut t13889: f32 = 0.0;
    let mut t13890: f32 = 0.0;
    let mut t13891: f32 = 0.0;
    let mut t13892: f32 = 0.0;
    let mut t13893: f32 = 0.0;
    let mut t13894: f32 = 0.0;
    let mut t13895: f32 = 0.0;
    let mut t13896: f32 = 0.0;
    let mut t13897: f32 = 0.0;
    let mut t13898: f32 = 0.0;
    let mut t13899: f32 = 0.0;
    let mut t13900: f32 = 0.0;
    let mut t13901: f32 = 0.0;
    let mut t13902: f32 = 0.0;
    let mut t13903: f32 = 0.0;
    let mut t13904: f32 = 0.0;
    let mut t13905: f32 = 0.0;
    let mut t13906: f32 = 0.0;
    let mut t13907: f32 = 0.0;
    let mut t13908: f32 = 0.0;
    let mut t13909: f32 = 0.0;
    let mut t13910: f32 = 0.0;
    let mut t13911: f32 = 0.0;
    let mut t13912: f32 = 0.0;
    let mut t13913: f32 = 0.0;
    let mut t13914: f32 = 0.0;
    let mut t13915: f32 = 0.0;
    let mut t13916: f32 = 0.0;
    let mut t13917: f32 = 0.0;
    let mut t13918: f32 = 0.0;
    let mut t13919: f32 = 0.0;
    let mut t13920: f32 = 0.0;
    let mut t13921: f32 = 0.0;
    let mut t13922: f32 = 0.0;
    let mut t13923: f32 = 0.0;
    let mut t13924: f32 = 0.0;
    let mut t13925: f32 = 0.0;
    let mut t13926: f32 = 0.0;
    let mut t13949: f32 = 0.0;
    let mut t13950: f32 = 0.0;
    let mut t13951: f32 = 0.0;
    let mut t13952: f32 = 0.0;
    let mut t13953: f32 = 0.0;
    let mut t13954: f32 = 0.0;
    let mut t13955: f32 = 0.0;
    let mut t13956: f32 = 0.0;
    let mut t13957: f32 = 0.0;
    let mut t13958: f32 = 0.0;
    let mut t13927: f32 = 0.0;
    let mut t13928: f32 = 0.0;
    let mut t13929: f32 = 0.0;
    let mut t13930: f32 = 0.0;
    let mut t13931: f32 = 0.0;
    let mut t13932: f32 = 0.0;
    let mut t13933: f32 = 0.0;
    let mut t13934: f32 = 0.0;
    let mut t13935: f32 = 0.0;
    let mut t13936: f32 = 0.0;
    let mut t13937: f32 = 0.0;
    let mut t13938: f32 = 0.0;
    let mut t13939: f32 = 0.0;
    let mut t13940: f32 = 0.0;
    let mut t13941: f32 = 0.0;
    let mut t13942: f32 = 0.0;
    let mut t13943: f32 = 0.0;
    let mut t13944: f32 = 0.0;
    let mut t13945: f32 = 0.0;
    let mut t13946: f32 = 0.0;
    let mut t13947: f32 = 0.0;
    t13886 = terrain.height(origin[0], origin[2]);
    t13887 = (axis[0] * 1.0_f32);
    t13888 = (axis[1] * 0.0_f32);
    t13889 = (0.0_f32 * axis[0]);
    t13890 = (0.0_f32 * axis[1]);
    t13891 = (t13888 - t13887);
    t13892 = (axis[2] * 1.0_f32);
    t13893 = (axis[2] * 0.0_f32);
    t13894 = (t13892 - t13890);
    t13895 = (t13889 - t13893);
    t13896 = (t13894 * t13894);
    t13897 = (t13895 * t13895);
    t13898 = (t13897 + t13896);
    t13899 = (t13891 * t13891);
    t13900 = (t13898 + t13899);
    t13901 = sqrt(t13900);
    t13902 = (t13901 + 0.0010000000474974513_f32);
    t13903 = (t13894 / t13902);
    t13904 = (t13895 / t13902);
    t13905 = (t13891 / t13902);
    t13906 = (t13904 * axis[0]);
    t13907 = (t13903 * axis[1]);
    t13908 = (t13903 * axis[2]);
    t13909 = (t13904 * axis[2]);
    t13910 = (t13906 - t13907);
    t13911 = (t13905 * axis[1]);
    t13912 = (t13905 * axis[0]);
    t13913 = (t13911 - t13909);
    t13914 = (t13908 - t13912);
    t13915 = (t13886 * 0.5_f32);
    t13916 = (axis[0] * 3.0_f32);
    t13917 = (axis[1] * 3.0_f32);
    t13918 = (axis[2] * 3.0_f32);
    t13919 = (t13913 * t13915);
    t13920 = (t13914 * t13915);
    t13921 = (t13910 * t13915);
    t13922 = (t13903 * 3.0_f32);
    t13923 = (t13904 * 3.0_f32);
    t13924 = (t13905 * 3.0_f32);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 144,
        points: vec![
            [origin[0], t13915, origin[2]],
            [t13922, t13923, t13924],
            [t13919, t13920, t13921],
            [t13916, t13917, t13918],
        ],
    });
    t13925 = (t13886 + 15.0_f32);
    t13926 = t13886;
    while (t13925 > t13926) {
        t13927 = (axis[0] * 3.0_f32);
        t13928 = (axis[1] * 3.0_f32);
        t13929 = (axis[2] * 3.0_f32);
        t13930 = (t13913 * 0.6000000238418579_f32);
        t13931 = (t13914 * 0.6000000238418579_f32);
        t13932 = (t13910 * 0.6000000238418579_f32);
        t13933 = (t13903 * 3.0_f32);
        t13934 = (t13904 * 3.0_f32);
        t13935 = (t13905 * 3.0_f32);
        t13936 = (t13926 + 0.6000000238418579_f32);
        out.push(Primitive {
            kind,
            shape: "box".into(),
            color: 144,
            points: vec![
                [origin[0], t13936, origin[2]],
                [t13933, t13934, t13935],
                [t13930, t13931, t13932],
                [t13927, t13928, t13929],
            ],
        });
        t13937 = (axis[0] * 3.0_f32);
        t13938 = (axis[1] * 3.0_f32);
        t13939 = (axis[2] * 3.0_f32);
        t13940 = (t13913 * 0.699999988079071_f32);
        t13941 = (t13914 * 0.699999988079071_f32);
        t13942 = (t13910 * 0.699999988079071_f32);
        t13943 = (t13903 * 3.0_f32);
        t13944 = (t13904 * 3.0_f32);
        t13945 = (t13905 * 3.0_f32);
        t13946 = (t13926 + 1.899999976158142_f32);
        out.push(Primitive {
            kind,
            shape: "box".into(),
            color: 184,
            points: vec![
                [origin[0], t13946, origin[2]],
                [t13943, t13944, t13945],
                [t13940, t13941, t13942],
                [t13937, t13938, t13939],
            ],
        });
        t13947 = (t13926 + 2.5999999046325684_f32);
        t13926 = t13947;
    }
    t13949 = (axis[0] * 3.0_f32);
    t13950 = (axis[1] * 3.0_f32);
    t13951 = (axis[2] * 3.0_f32);
    t13952 = (t13913 * 0.6000000238418579_f32);
    t13953 = (t13914 * 0.6000000238418579_f32);
    t13954 = (t13910 * 0.6000000238418579_f32);
    t13955 = (t13903 * 3.0_f32);
    t13956 = (t13904 * 3.0_f32);
    t13957 = (t13905 * 3.0_f32);
    t13958 = (t13926 + 0.6000000238418579_f32);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 144,
        points: vec![
            [origin[0], t13958, origin[2]],
            [t13955, t13956, t13957],
            [t13952, t13953, t13954],
            [t13949, t13950, t13951],
        ],
    });
}

pub fn kind_29(
    kind: u8,
    terrain: &Terrain,
    origin: V3,
    axis: V3,
    water: f32,
    rng: &mut RandomState,
    out: &mut Vec<Primitive>,
) {
    let mut t13959: f32 = 0.0;
    let mut t13961: f32 = 0.0;
    let mut t13962: f32 = 0.0;
    let mut t13964: f32 = 0.0;
    let mut t13965: f32 = 0.0;
    let mut t13967: f32 = 0.0;
    let mut t13968: f32 = 0.0;
    let mut t13970: f32 = 0.0;
    let mut t13971: f32 = 0.0;
    let mut t13972: f32 = 0.0;
    let mut t13973: f32 = 0.0;
    let mut t13974: f32 = 0.0;
    let mut t13975: f32 = 0.0;
    let mut t13976: f32 = 0.0;
    let mut t13977: f32 = 0.0;
    let mut t13978: f32 = 0.0;
    let mut t13979: f32 = 0.0;
    let mut t13980: f32 = 0.0;
    let mut t13981: f32 = 0.0;
    let mut t13982: f32 = 0.0;
    let mut t13983: f32 = 0.0;
    let mut t13984: f32 = 0.0;
    let mut t13985: f32 = 0.0;
    let mut t13986: f32 = 0.0;
    let mut t13987: f32 = 0.0;
    let mut t13988: f32 = 0.0;
    let mut t13989: f32 = 0.0;
    let mut t13990: f32 = 0.0;
    let mut t13991: f32 = 0.0;
    let mut t13992: f32 = 0.0;
    let mut t13993: f32 = 0.0;
    let mut t13994: f32 = 0.0;
    let mut t13995: f32 = 0.0;
    let mut t13996: f32 = 0.0;
    let mut t13997: f32 = 0.0;
    let mut t13998: f32 = 0.0;
    let mut t13999: f32 = 0.0;
    let mut t14000: f32 = 0.0;
    let mut t14001: f32 = 0.0;
    let mut t14002: f32 = 0.0;
    let mut t14003: f32 = 0.0;
    let mut t14004: f32 = 0.0;
    let mut t14005: f32 = 0.0;
    let mut t14006: f32 = 0.0;
    let mut t14007: f32 = 0.0;
    let mut t14008: f32 = 0.0;
    let mut t14009: f32 = 0.0;
    let mut t14010: f32 = 0.0;
    let mut t14011: f32 = 0.0;
    let mut t14012: f32 = 0.0;
    let mut t14013: f32 = 0.0;
    let mut t14014: f32 = 0.0;
    let mut t14015: f32 = 0.0;
    let mut t14016: f32 = 0.0;
    let mut t14017: f32 = 0.0;
    let mut t14018: f32 = 0.0;
    let mut t14019: f32 = 0.0;
    let mut t14020: f32 = 0.0;
    let mut t14021: f32 = 0.0;
    let mut t14022: f32 = 0.0;
    let mut t14023: f32 = 0.0;
    let mut t14024: f32 = 0.0;
    let mut t14025: f32 = 0.0;
    let mut t14026: f32 = 0.0;
    let mut t14027: f32 = 0.0;
    let mut t14028: f32 = 0.0;
    let mut t14029: f32 = 0.0;
    let mut t14030: f32 = 0.0;
    let mut t14031: f32 = 0.0;
    let mut t14032: f32 = 0.0;
    let mut t14033: f32 = 0.0;
    let mut t14034: f32 = 0.0;
    let mut t14035: f32 = 0.0;
    let mut t14036: f32 = 0.0;
    let mut t14037: f32 = 0.0;
    let mut t14038: f32 = 0.0;
    let mut t14039: f32 = 0.0;
    let mut t14040: f32 = 0.0;
    let mut t14041: f32 = 0.0;
    let mut t14042: f32 = 0.0;
    let mut t14043: f32 = 0.0;
    let mut t14044: f32 = 0.0;
    let mut t14045: f32 = 0.0;
    let mut t14046: f32 = 0.0;
    let mut t14047: f32 = 0.0;
    let mut t14048: f32 = 0.0;
    let mut t14049: f32 = 0.0;
    let mut t14050: f32 = 0.0;
    let mut t14051: f32 = 0.0;
    let mut t14052: f32 = 0.0;
    let mut t14053: f32 = 0.0;
    let mut t14054: f32 = 0.0;
    let mut t14055: f32 = 0.0;
    let mut t14056: f32 = 0.0;
    let mut t14057: f32 = 0.0;
    let mut t14058: f32 = 0.0;
    let mut t14059: f32 = 0.0;
    let mut t14060: f32 = 0.0;
    let mut t14061: f32 = 0.0;
    let mut t14062: f32 = 0.0;
    let mut t14063: f32 = 0.0;
    let mut t14064: f32 = 0.0;
    let mut t14065: f32 = 0.0;
    let mut t14066: f32 = 0.0;
    let mut t14067: f32 = 0.0;
    let mut t14068: f32 = 0.0;
    let mut t14069: f32 = 0.0;
    let mut t14070: f32 = 0.0;
    let mut t14071: f32 = 0.0;
    let mut t14072: f32 = 0.0;
    let mut t14073: f32 = 0.0;
    let mut t14074: f32 = 0.0;
    let mut t14075: f32 = 0.0;
    let mut t14076: f32 = 0.0;
    let mut t14077: f32 = 0.0;
    let mut t14078: f32 = 0.0;
    let mut t14079: f32 = 0.0;
    let mut t14080: f32 = 0.0;
    let mut t14081: f32 = 0.0;
    let mut t14082: f32 = 0.0;
    let mut t14083: f32 = 0.0;
    let mut t14084: f32 = 0.0;
    let mut t14085: f32 = 0.0;
    let mut t14086: f32 = 0.0;
    let mut t14087: f32 = 0.0;
    let mut t14088: f32 = 0.0;
    let mut t14089: f32 = 0.0;
    let mut t14090: f32 = 0.0;
    t13959 = (axis[0] * 3.0_f32);
    t13961 = (axis[2] * 3.0_f32);
    t13962 = (t13959 + origin[0]);
    t13964 = (t13961 + origin[2]);
    t13965 = (axis[0] * 3.0_f32);
    t13967 = (axis[2] * 3.0_f32);
    t13968 = (origin[0] - t13965);
    t13970 = (origin[2] - t13967);
    t13971 = terrain.height(t13962, t13964);
    t13972 = terrain.height(t13968, t13970);
    t13973 = (t13971 - t13972);
    t13974 = (t13973 / 3.0_f32);
    t13975 = (t13974 * 0.5_f32);
    t13976 = (axis[0] * axis[0]);
    t13977 = (t13975 * t13975);
    t13978 = (axis[2] * axis[2]);
    t13979 = (t13976 + t13977);
    t13980 = (t13979 + t13978);
    t13981 = sqrt(t13980);
    t13982 = (t13981 + 0.0010000000474974513_f32);
    t13983 = (axis[0] / t13982);
    t13984 = (t13975 / t13982);
    t13985 = (axis[2] / t13982);
    t13986 = (t13972 + t13971);
    t13987 = (t13986 * 0.5_f32);
    t13988 = (t13984 * 0.0_f32);
    t13989 = (t13983 * 1.0_f32);
    t13990 = (0.0_f32 * t13983);
    t13991 = (t13988 - t13989);
    t13992 = (0.0_f32 * t13984);
    t13993 = (t13985 * 0.0_f32);
    t13994 = (t13985 * 1.0_f32);
    t13995 = (t13990 - t13993);
    t13996 = (t13994 - t13992);
    t13997 = (t13996 * t13996);
    t13998 = (t13995 * t13995);
    t13999 = (t13998 + t13997);
    t14000 = (t13991 * t13991);
    t14001 = (t13999 + t14000);
    t14002 = sqrt(t14001);
    t14003 = (t14002 + 0.0010000000474974513_f32);
    t14004 = (t13996 / t14003);
    t14005 = (t13995 / t14003);
    t14006 = (t13991 / t14003);
    t14007 = (t14005 * t13983);
    t14008 = (t14004 * t13984);
    t14009 = (t14004 * t13985);
    t14010 = (t14005 * t13985);
    t14011 = (t14007 - t14008);
    t14012 = (t14006 * t13984);
    t14013 = (t14006 * t13983);
    t14014 = (t14012 - t14010);
    t14015 = (t14009 - t14013);
    t14016 = (t13983 * 3.0_f32);
    t14017 = (t13984 * 3.0_f32);
    t14018 = (t13985 * 3.0_f32);
    t14019 = (t14014 * 0.10000000149011612_f32);
    t14020 = (t14015 * 0.10000000149011612_f32);
    t14021 = (t14011 * 0.10000000149011612_f32);
    t14022 = (t14004 * 0.20000000298023224_f32);
    t14023 = (t14005 * 0.20000000298023224_f32);
    t14024 = (t14006 * 0.20000000298023224_f32);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 184,
        points: vec![
            [origin[0], t13987, origin[2]],
            [t14022, t14023, t14024],
            [t14019, t14020, t14021],
            [t14016, t14017, t14018],
        ],
    });
    t14025 = (t13983 * 3.0_f32);
    t14026 = (t13984 * 3.0_f32);
    t14027 = (t13985 * 3.0_f32);
    t14028 = (t14014 * 0.10000000149011612_f32);
    t14029 = (t14015 * 0.10000000149011612_f32);
    t14030 = (t14011 * 0.10000000149011612_f32);
    t14031 = (t14004 * 0.20000000298023224_f32);
    t14032 = (t14005 * 0.20000000298023224_f32);
    t14033 = (t14006 * 0.20000000298023224_f32);
    t14034 = (t14014 * 0.30000001192092896_f32);
    t14035 = (t14015 * 0.30000001192092896_f32);
    t14036 = (t14011 * 0.30000001192092896_f32);
    t14037 = (t14034 + origin[0]);
    t14038 = (t14035 + t13987);
    t14039 = (t14036 + origin[2]);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 184,
        points: vec![
            [t14037, t14038, t14039],
            [t14031, t14032, t14033],
            [t14028, t14029, t14030],
            [t14025, t14026, t14027],
        ],
    });
    t14040 = (t13983 * 3.0_f32);
    t14041 = (t13984 * 3.0_f32);
    t14042 = (t13985 * 3.0_f32);
    t14043 = (t14014 * 0.10000000149011612_f32);
    t14044 = (t14015 * 0.10000000149011612_f32);
    t14045 = (t14011 * 0.10000000149011612_f32);
    t14046 = (t14004 * 0.20000000298023224_f32);
    t14047 = (t14005 * 0.20000000298023224_f32);
    t14048 = (t14006 * 0.20000000298023224_f32);
    t14049 = (t14014 * 0.6000000238418579_f32);
    t14050 = (t14015 * 0.6000000238418579_f32);
    t14051 = (t14011 * 0.6000000238418579_f32);
    t14052 = (t14049 + origin[0]);
    t14053 = (t14050 + t13987);
    t14054 = (t14051 + origin[2]);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 184,
        points: vec![
            [t14052, t14053, t14054],
            [t14046, t14047, t14048],
            [t14043, t14044, t14045],
            [t14040, t14041, t14042],
        ],
    });
    t14055 = (t13983 * 0.10000000149011612_f32);
    t14056 = (t13984 * 0.10000000149011612_f32);
    t14057 = (t13985 * 0.10000000149011612_f32);
    t14058 = (t14014 * 0.75_f32);
    t14059 = (t14015 * 0.75_f32);
    t14060 = (t14011 * 0.75_f32);
    t14061 = (t14004 * 0.10000000149011612_f32);
    t14062 = (t14005 * 0.10000000149011612_f32);
    t14063 = (t14006 * 0.10000000149011612_f32);
    t14064 = (t14004 * 0.25_f32);
    t14065 = (t14005 * 0.25_f32);
    t14066 = (t14006 * 0.25_f32);
    t14067 = (t13983 * 2.950000047683716_f32);
    t14068 = (t13984 * 2.950000047683716_f32);
    t14069 = (t13985 * 2.950000047683716_f32);
    t14070 = (origin[0] - t14067);
    t14071 = (t13987 - t14068);
    t14072 = (origin[2] - t14069);
    t14073 = (t14070 - t14064);
    t14074 = (t14071 - t14065);
    t14075 = (t14072 - t14066);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 184,
        points: vec![
            [t14073, t14074, t14075],
            [t14061, t14062, t14063],
            [t14058, t14059, t14060],
            [t14055, t14056, t14057],
        ],
    });
    t14076 = (t13983 * 0.10000000149011612_f32);
    t14077 = (t13984 * 0.10000000149011612_f32);
    t14078 = (t13985 * 0.10000000149011612_f32);
    t14079 = (t14014 * 0.75_f32);
    t14080 = (t14015 * 0.75_f32);
    t14081 = (t14011 * 0.75_f32);
    t14082 = (t14004 * 0.10000000149011612_f32);
    t14083 = (t14005 * 0.10000000149011612_f32);
    t14084 = (t14006 * 0.10000000149011612_f32);
    t14085 = (t14004 * 0.25_f32);
    t14086 = (t14005 * 0.25_f32);
    t14087 = (t14006 * 0.25_f32);
    t14088 = (origin[0] - t14085);
    t14089 = (t13987 - t14086);
    t14090 = (origin[2] - t14087);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 184,
        points: vec![
            [t14088, t14089, t14090],
            [t14082, t14083, t14084],
            [t14079, t14080, t14081],
            [t14076, t14077, t14078],
        ],
    });
}

#[rustfmt::skip]
pub fn kind_30(kind:u8,terrain:&Terrain,origin:V3,axis:V3,water:f32,rng:&mut RandomState,out:&mut Vec<Primitive>) {
let mut t14091:f32=0.0;
let mut t14092:f32=0.0;
let mut t14093:f32=0.0;
let mut t14094:f32=0.0;
let mut t14095:f32=0.0;
let mut t14096:f32=0.0;
let mut t14097:f32=0.0;
let mut t14098:f32=0.0;
let mut t14099:f32=0.0;
let mut t14100:f32=0.0;
let mut t14101:f32=0.0;
let mut t14102:f32=0.0;
let mut t14103:f32=0.0;
let mut t14104:f32=0.0;
let mut t14105:f32=0.0;
let mut t14106:f32=0.0;
let mut t14107:f32=0.0;
let mut t14108:f32=0.0;
let mut t14109:f32=0.0;
let mut t14110:f32=0.0;
let mut t14111:f32=0.0;
let mut t14112:f32=0.0;
let mut t14113:f32=0.0;
let mut t14114:f32=0.0;
let mut t14115:f32=0.0;
let mut t14116:f32=0.0;
let mut t14117:f32=0.0;
let mut t14118:f32=0.0;
let mut t14119:f32=0.0;
let mut t14120:f32=0.0;
let mut t14121:f32=0.0;
let mut t14122:f32=0.0;
let mut t14123:f32=0.0;
let mut t14124:f32=0.0;
let mut t14125:f32=0.0;
let mut t14126:f32=0.0;
let mut t14127:f32=0.0;
let mut t14128:f32=0.0;
let mut t14129:f32=0.0;
let mut t14130:f32=0.0;
let mut t14131:f32=0.0;
let mut t14132:f32=0.0;
let mut t14133:f32=0.0;
let mut t14134:f32=0.0;
let mut t14135:f32=0.0;
let mut t14136:f32=0.0;
let mut t14137:f32=0.0;
let mut t14138:f32=0.0;
let mut t14139:f32=0.0;
let mut t14140:f32=0.0;
let mut t14141:f32=0.0;
let mut t14142:f32=0.0;
let mut t14143:f32=0.0;
let mut t14144:f32=0.0;
let mut t14145:f32=0.0;
let mut t14146:f32=0.0;
let mut t14147:f32=0.0;
let mut t14148:f32=0.0;
let mut t14149:f32=0.0;
let mut t14150:f32=0.0;
let mut t14151:f32=0.0;
let mut t14152:f32=0.0;
let mut t14153:f32=0.0;
let mut t14154:f32=0.0;
let mut t14155:f32=0.0;
let mut t14156:f32=0.0;
let mut t14157:f32=0.0;
let mut t14158:f32=0.0;
let mut t14159:f32=0.0;
let mut t14160:f32=0.0;
let mut t14161:f32=0.0;
let mut t14162:f32=0.0;
let mut t14163:f32=0.0;
let mut t14164:f32=0.0;
let mut t14165:f32=0.0;
let mut t14166:f32=0.0;
let mut t14167:f32=0.0;
let mut t14168:f32=0.0;
let mut t14169:f32=0.0;
let mut t14170:f32=0.0;
let mut t14171:f32=0.0;
let mut t14172:f32=0.0;
let mut t14173:f32=0.0;
let mut t14174:f32=0.0;
let mut t14175:f32=0.0;
let mut t14176:bool=false;
let mut t14201:f32=0.0;
let mut t14202:f32=0.0;
let mut t14203:f32=0.0;
let mut t14204:f32=0.0;
let mut t14205:f32=0.0;
let mut t14206:f32=0.0;
let mut t14207:f32=0.0;
let mut t14208:f32=0.0;
let mut t14209:bool=false;
let mut t14234:f32=0.0;
let mut t14235:f32=0.0;
let mut t14236:f32=0.0;
let mut t14237:f32=0.0;
let mut t14238:f32=0.0;
let mut t14239:f32=0.0;
let mut t14240:f32=0.0;
let mut t14241:f32=0.0;
let mut t14242:bool=false;
let mut t14267:f32=0.0;
let mut t14268:f32=0.0;
let mut t14269:f32=0.0;
let mut t14270:f32=0.0;
let mut t14271:f32=0.0;
let mut t14272:f32=0.0;
let mut t14273:f32=0.0;
let mut t14274:f32=0.0;
let mut t14275:bool=false;
let mut t14300:f32=0.0;
let mut t14301:f32=0.0;
let mut t14302:f32=0.0;
let mut t14303:f32=0.0;
let mut t14304:f32=0.0;
let mut t14305:f32=0.0;
let mut t14306:f32=0.0;
let mut t14307:f32=0.0;
let mut t14308:f32=0.0;
let mut t14309:f32=0.0;
let mut t14310:f32=0.0;
let mut t14311:f32=0.0;
let mut t14312:f32=0.0;
let mut t14313:f32=0.0;
let mut t14314:f32=0.0;
let mut t14315:f32=0.0;
let mut t14316:f32=0.0;
let mut t14317:f32=0.0;
let mut t14318:f32=0.0;
let mut t14319:f32=0.0;
let mut t14320:f32=0.0;
let mut t14321:f32=0.0;
let mut t14322:f32=0.0;
let mut t14323:f32=0.0;
let mut t14324:f32=0.0;
let mut t14325:f32=0.0;
let mut t14326:f32=0.0;
let mut t14327:f32=0.0;
let mut t14328:f32=0.0;
let mut t14329:f32=0.0;
let mut t14330:f32=0.0;
let mut t14331:f32=0.0;
let mut t14332:f32=0.0;
let mut t14333:f32=0.0;
let mut t14334:f32=0.0;
let mut t14335:f32=0.0;
let mut t14336:f32=0.0;
let mut t14337:f32=0.0;
let mut t14338:f32=0.0;
let mut t14339:f32=0.0;
let mut t14340:f32=0.0;
let mut t14341:f32=0.0;
let mut t14342:f32=0.0;
let mut t14343:f32=0.0;
let mut t14344:f32=0.0;
let mut t14345:f32=0.0;
let mut t14346:f32=0.0;
let mut t14347:f32=0.0;
let mut t14348:f32=0.0;
let mut t14349:f32=0.0;
let mut t14350:f32=0.0;
let mut t14351:f32=0.0;
let mut t14352:f32=0.0;
let mut t14353:f32=0.0;
let mut t14354:f32=0.0;
let mut t14355:f32=0.0;
let mut t14356:f32=0.0;
let mut t14357:f32=0.0;
let mut t14358:f32=0.0;
let mut t14359:f32=0.0;
let mut t14360:f32=0.0;
let mut t14361:f32=0.0;
let mut t14362:f32=0.0;
let mut t14363:f32=0.0;
let mut t14364:f32=0.0;
let mut t14365:f32=0.0;
let mut t14366:f32=0.0;
let mut t14367:f32=0.0;
let mut t14368:f32=0.0;
let mut t14369:f32=0.0;
let mut t14370:f32=0.0;
let mut t14371:f32=0.0;
let mut t14372:f32=0.0;
let mut t14373:f32=0.0;
let mut t14374:f32=0.0;
let mut t14375:f32=0.0;
let mut t14376:f32=0.0;
let mut t14377:f32=0.0;
let mut t14378:f32=0.0;
let mut t14379:f32=0.0;
let mut t14380:f32=0.0;
let mut t14381:f32=0.0;
let mut t14382:f32=0.0;
let mut t14383:f32=0.0;
let mut t14384:f32=0.0;
let mut t14385:f32=0.0;
let mut t14386:f32=0.0;
let mut t14387:f32=0.0;
let mut t14388:f32=0.0;
let mut t14389:f32=0.0;
let mut t14390:f32=0.0;
let mut t14391:f32=0.0;
let mut t14392:f32=0.0;
let mut t14393:f32=0.0;
let mut t14394:f32=0.0;
let mut t14395:f32=0.0;
let mut t14396:f32=0.0;
let mut t14397:f32=0.0;
let mut t14398:f32=0.0;
let mut t14399:f32=0.0;
let mut t14400:f32=0.0;
let mut t14401:f32=0.0;
let mut t14402:f32=0.0;
let mut t14403:f32=0.0;
let mut t14404:f32=0.0;
let mut t14405:f32=0.0;
let mut t14406:f32=0.0;
let mut t14407:f32=0.0;
let mut t14408:f32=0.0;
let mut t14409:f32=0.0;
let mut t14410:f32=0.0;
let mut t14411:f32=0.0;
let mut t14412:f32=0.0;
let mut t14413:f32=0.0;
let mut t14414:f32=0.0;
let mut t14415:f32=0.0;
let mut t14416:f32=0.0;
let mut t14417:f32=0.0;
let mut t14418:f32=0.0;
let mut t14419:f32=0.0;
let mut t14420:f32=0.0;
let mut t14421:f32=0.0;
let mut t14422:f32=0.0;
let mut t14423:f32=0.0;
let mut t14424:f32=0.0;
let mut t14425:f32=0.0;
let mut t14426:f32=0.0;
let mut t14427:f32=0.0;
let mut t14428:f32=0.0;
let mut t14429:f32=0.0;
let mut t14430:f32=0.0;
let mut t14431:f32=0.0;
let mut t14432:f32=0.0;
let mut t14433:f32=0.0;
let mut t14434:f32=0.0;
let mut t14435:f32=0.0;
let mut t14436:f32=0.0;
let mut t14437:f32=0.0;
let mut t14438:f32=0.0;
let mut t14439:f32=0.0;
let mut t14440:f32=0.0;
let mut t14441:f32=0.0;
let mut t14442:f32=0.0;
let mut t14443:f32=0.0;
let mut t14444:f32=0.0;
let mut t14445:f32=0.0;
let mut t14446:f32=0.0;
let mut t14447:f32=0.0;
let mut t14448:f32=0.0;
let mut t14449:f32=0.0;
let mut t14450:f32=0.0;
let mut t14451:f32=0.0;
let mut t14452:f32=0.0;
let mut t14453:f32=0.0;
let mut t14454:f32=0.0;
let mut t14455:f32=0.0;
let mut t14456:f32=0.0;
let mut t14457:f32=0.0;
let mut t14458:f32=0.0;
let mut t14459:f32=0.0;
let mut t14460:f32=0.0;
let mut t14461:f32=0.0;
let mut t14462:f32=0.0;
let mut t14463:f32=0.0;
let mut t14464:f32=0.0;
let mut t14465:f32=0.0;
let mut t14466:f32=0.0;
let mut t14467:f32=0.0;
let mut t14468:f32=0.0;
let mut t14469:f32=0.0;
let mut t14470:f32=0.0;
let mut t14471:f32=0.0;
let mut t14472:f32=0.0;
let mut t14473:f32=0.0;
let mut t14474:f32=0.0;
let mut t14475:f32=0.0;
let mut t14476:f32=0.0;
let mut t14477:f32=0.0;
let mut t14478:f32=0.0;
let mut t14479:f32=0.0;
let mut t14480:f32=0.0;
let mut t14481:f32=0.0;
let mut t14482:f32=0.0;
let mut t14483:f32=0.0;
let mut t14484:f32=0.0;
let mut t14485:f32=0.0;
let mut t14486:f32=0.0;
let mut t14487:f32=0.0;
let mut t14488:f32=0.0;
let mut t14489:f32=0.0;
let mut t14490:f32=0.0;
let mut t14491:f32=0.0;
let mut t14492:f32=0.0;
let mut t14493:f32=0.0;
let mut t14494:f32=0.0;
let mut t14495:f32=0.0;
let mut t14496:f32=0.0;
let mut t14497:f32=0.0;
let mut t14498:f32=0.0;
let mut t14499:f32=0.0;
let mut t14500:f32=0.0;
let mut t14501:f32=0.0;
let mut t14502:f32=0.0;
let mut t14503:f32=0.0;
let mut t14504:f32=0.0;
let mut t14505:f32=0.0;
let mut t14506:f32=0.0;
let mut t14507:f32=0.0;
let mut t14508:f32=0.0;
let mut t14509:f32=0.0;
let mut t14510:f32=0.0;
let mut t14511:f32=0.0;
let mut t14512:f32=0.0;
let mut t14513:f32=0.0;
let mut t14514:f32=0.0;
let mut t14515:f32=0.0;
let mut t14516:f32=0.0;
let mut t14517:f32=0.0;
let mut t14518:f32=0.0;
let mut t14519:f32=0.0;
let mut t14520:f32=0.0;
let mut t14521:f32=0.0;
let mut t14522:f32=0.0;
let mut t14523:f32=0.0;
let mut t14524:f32=0.0;
let mut t14525:f32=0.0;
let mut t14526:f32=0.0;
let mut t14527:f32=0.0;
let mut t14528:f32=0.0;
let mut t14529:f32=0.0;
let mut t14530:f32=0.0;
let mut t14531:f32=0.0;
let mut t14532:f32=0.0;
let mut t14533:f32=0.0;
let mut t14534:f32=0.0;
let mut t14535:f32=0.0;
let mut t14536:f32=0.0;
let mut t14537:f32=0.0;
let mut t14538:f32=0.0;
let mut t14539:f32=0.0;
let mut t14540:f32=0.0;
let mut t14541:f32=0.0;
let mut t14542:f32=0.0;
let mut t14543:f32=0.0;
let mut t14544:f32=0.0;
let mut t14545:f32=0.0;
let mut t14546:f32=0.0;
let mut t14547:f32=0.0;
let mut t14548:f32=0.0;
let mut t14549:f32=0.0;
let mut t14550:f32=0.0;
let mut t14551:f32=0.0;
let mut t14552:f32=0.0;
let mut t14553:f32=0.0;
let mut t14554:f32=0.0;
let mut t14555:f32=0.0;
let mut t14556:f32=0.0;
let mut t14557:f32=0.0;
let mut t14558:f32=0.0;
let mut t14559:f32=0.0;
let mut t14560:f32=0.0;
let mut t14561:f32=0.0;
let mut t14562:f32=0.0;
let mut t14563:f32=0.0;
let mut t14564:f32=0.0;
let mut t14565:f32=0.0;
let mut t14566:f32=0.0;
let mut t14567:f32=0.0;
let mut t14568:f32=0.0;
let mut t14569:f32=0.0;
let mut t14570:f32=0.0;
let mut t14571:f32=0.0;
let mut t14572:f32=0.0;
let mut t14573:f32=0.0;
let mut t14574:f32=0.0;
let mut t14575:f32=0.0;
let mut t14576:f32=0.0;
let mut t14577:f32=0.0;
let mut t14578:f32=0.0;
let mut t14579:f32=0.0;
let mut t14580:f32=0.0;
let mut t14581:f32=0.0;
let mut t14582:f32=0.0;
let mut t14583:f32=0.0;
let mut t14584:f32=0.0;
let mut t14585:f32=0.0;
let mut t14586:f32=0.0;
let mut t14587:f32=0.0;
let mut t14588:f32=0.0;
let mut t14589:f32=0.0;
let mut t14590:f32=0.0;
let mut t14591:f32=0.0;
let mut t14592:f32=0.0;
let mut t14593:f32=0.0;
let mut t14594:f32=0.0;
let mut t14595:f32=0.0;
let mut t14596:f32=0.0;
let mut t14597:f32=0.0;
let mut t14598:f32=0.0;
let mut t14599:f32=0.0;
let mut t14600:f32=0.0;
let mut t14601:f32=0.0;
let mut t14602:f32=0.0;
let mut t14603:f32=0.0;
let mut t14604:f32=0.0;
let mut t14605:f32=0.0;
let mut t14606:f32=0.0;
let mut t14607:f32=0.0;
let mut t14608:f32=0.0;
let mut t14609:f32=0.0;
let mut t14610:f32=0.0;
let mut t14611:f32=0.0;
let mut t14612:f32=0.0;
let mut t14613:f32=0.0;
let mut t14614:f32=0.0;
let mut t14615:f32=0.0;
let mut t14616:f32=0.0;
let mut t14617:f32=0.0;
let mut t14618:f32=0.0;
let mut t14619:f32=0.0;
let mut t14620:f32=0.0;
let mut t14621:f32=0.0;
let mut t14622:f32=0.0;
let mut t14623:f32=0.0;
let mut t14624:f32=0.0;
let mut t14625:f32=0.0;
let mut t14626:f32=0.0;
let mut t14627:f32=0.0;
let mut t14628:f32=0.0;
let mut t14629:f32=0.0;
let mut t14630:f32=0.0;
let mut t14631:f32=0.0;
let mut t14632:f32=0.0;
let mut t14633:f32=0.0;
let mut t14634:f32=0.0;
let mut t14635:f32=0.0;
let mut t14636:f32=0.0;
let mut t14637:f32=0.0;
let mut t14638:f32=0.0;
let mut t14639:f32=0.0;
let mut t14640:f32=0.0;
let mut t14641:f32=0.0;
let mut t14642:f32=0.0;
let mut t14643:f32=0.0;
let mut t14644:f32=0.0;
let mut t14645:f32=0.0;
let mut t14646:f32=0.0;
let mut t14647:f32=0.0;
let mut t14648:f32=0.0;
let mut t14649:f32=0.0;
let mut t14650:f32=0.0;
let mut t14651:f32=0.0;
let mut t14652:f32=0.0;
let mut t14653:f32=0.0;
let mut t14654:f32=0.0;
let mut t14655:f32=0.0;
let mut t14656:f32=0.0;
let mut t14657:f32=0.0;
let mut t14658:f32=0.0;
let mut t14659:f32=0.0;
let mut t14660:f32=0.0;
let mut t14661:f32=0.0;
let mut t14662:f32=0.0;
let mut t14663:f32=0.0;
let mut t14664:f32=0.0;
let mut t14665:f32=0.0;
let mut t14666:f32=0.0;
let mut t14667:f32=0.0;
let mut t14668:f32=0.0;
let mut t14669:f32=0.0;
let mut t14670:f32=0.0;
let mut t14671:f32=0.0;
let mut t14672:f32=0.0;
let mut t14673:f32=0.0;
let mut t14674:f32=0.0;
let mut t14675:f32=0.0;
let mut t14676:f32=0.0;
let mut t14677:f32=0.0;
let mut t14678:f32=0.0;
let mut t14679:f32=0.0;
let mut t14680:f32=0.0;
let mut t14681:f32=0.0;
let mut t14682:f32=0.0;
let mut t14683:f32=0.0;
let mut t14684:f32=0.0;
let mut t14685:f32=0.0;
let mut t14686:f32=0.0;
let mut t14687:f32=0.0;
let mut t14688:f32=0.0;
let mut t14689:f32=0.0;
let mut t14690:f32=0.0;
let mut t14691:f32=0.0;
let mut t14692:f32=0.0;
let mut t14693:f32=0.0;
let mut t14694:f32=0.0;
let mut t14695:f32=0.0;
let mut t14696:f32=0.0;
let mut t14697:f32=0.0;
let mut t14698:f32=0.0;
let mut t14699:f32=0.0;
let mut t14700:f32=0.0;
let mut t14701:f32=0.0;
let mut t14702:f32=0.0;
let mut t14703:f32=0.0;
let mut t14704:f32=0.0;
let mut t14705:f32=0.0;
let mut t14706:f32=0.0;
let mut t14707:f32=0.0;
let mut t14708:f32=0.0;
let mut t14709:f32=0.0;
let mut t14710:f32=0.0;
let mut t14711:f32=0.0;
let mut t14712:f32=0.0;
let mut t14713:f32=0.0;
let mut t14714:f32=0.0;
let mut t14715:f32=0.0;
let mut t14716:f32=0.0;
let mut t14717:f32=0.0;
let mut t14718:f32=0.0;
let mut t14719:f32=0.0;
let mut t14720:f32=0.0;
let mut t14721:f32=0.0;
let mut t14722:f32=0.0;
let mut t14723:f32=0.0;
let mut t14724:f32=0.0;
let mut t14725:f32=0.0;
let mut t14726:f32=0.0;
let mut t14727:f32=0.0;
let mut t14728:f32=0.0;
let mut t14729:f32=0.0;
let mut t14730:f32=0.0;
let mut t14731:f32=0.0;
let mut t14732:f32=0.0;
let mut t14733:f32=0.0;
let mut t14734:f32=0.0;
let mut t14735:f32=0.0;
let mut t14736:f32=0.0;
let mut t14737:f32=0.0;
let mut t14738:f32=0.0;
let mut t14739:f32=0.0;
let mut t14740:f32=0.0;
let mut t14741:f32=0.0;
let mut t14742:f32=0.0;
let mut t14743:f32=0.0;
let mut t14744:f32=0.0;
let mut t14745:f32=0.0;
let mut t14746:f32=0.0;
let mut t14747:f32=0.0;
let mut t14748:f32=0.0;
let mut t14749:f32=0.0;
let mut t14750:f32=0.0;
let mut t14751:f32=0.0;
let mut t14752:f32=0.0;
let mut t14753:f32=0.0;
let mut t14754:f32=0.0;
let mut t14755:f32=0.0;
let mut t14756:f32=0.0;
let mut t14757:f32=0.0;
let mut t14758:f32=0.0;
let mut t14759:f32=0.0;
let mut t14760:f32=0.0;
let mut t14761:f32=0.0;
let mut t14762:f32=0.0;
let mut t14763:f32=0.0;
let mut t14764:f32=0.0;
let mut t14765:f32=0.0;
let mut t14766:f32=0.0;
let mut t14767:f32=0.0;
let mut t14768:f32=0.0;
let mut t14769:f32=0.0;
let mut t14770:f32=0.0;
let mut t14771:f32=0.0;
let mut t14772:f32=0.0;
let mut t14773:f32=0.0;
let mut t14774:f32=0.0;
let mut t14775:f32=0.0;
let mut t14776:f32=0.0;
let mut t14777:f32=0.0;
let mut t14778:f32=0.0;
let mut t14779:f32=0.0;
let mut t14780:f32=0.0;
let mut t14781:f32=0.0;
let mut t14782:f32=0.0;
let mut t14783:f32=0.0;
let mut t14784:f32=0.0;
let mut t14785:f32=0.0;
let mut t14786:f32=0.0;
let mut t14787:f32=0.0;
let mut t14788:f32=0.0;
let mut t14789:f32=0.0;
let mut t14790:f32=0.0;
let mut t14791:f32=0.0;
let mut t14792:f32=0.0;
let mut t14793:f32=0.0;
let mut t14794:f32=0.0;
let mut t14795:f32=0.0;
let mut t14796:f32=0.0;
let mut t14797:f32=0.0;
let mut t14798:f32=0.0;
let mut t14799:f32=0.0;
let mut t14800:f32=0.0;
let mut t14801:f32=0.0;
let mut t14802:f32=0.0;
let mut t14803:f32=0.0;
let mut t14804:f32=0.0;
let mut t14805:f32=0.0;
let mut t14806:f32=0.0;
let mut t14807:f32=0.0;
let mut t14808:f32=0.0;
let mut t14809:f32=0.0;
let mut t14810:f32=0.0;
let mut t14811:f32=0.0;
let mut t14812:f32=0.0;
let mut t14813:f32=0.0;
let mut t14814:f32=0.0;
let mut t14815:f32=0.0;
let mut t14816:f32=0.0;
let mut t14817:f32=0.0;
let mut t14818:f32=0.0;
let mut t14819:f32=0.0;
let mut t14820:f32=0.0;
let mut t14821:f32=0.0;
let mut t14822:f32=0.0;
let mut t14823:f32=0.0;
let mut t14824:f32=0.0;
let mut t14825:f32=0.0;
let mut t14826:f32=0.0;
let mut t14827:f32=0.0;
let mut t14828:f32=0.0;
let mut t14829:f32=0.0;
let mut t14830:f32=0.0;
let mut t14831:f32=0.0;
let mut t14832:f32=0.0;
let mut t14833:f32=0.0;
let mut t14834:f32=0.0;
let mut t14835:f32=0.0;
let mut t14836:f32=0.0;
let mut t14837:f32=0.0;
let mut t14838:f32=0.0;
let mut t14839:f32=0.0;
let mut t14840:f32=0.0;
let mut t14841:f32=0.0;
let mut t14842:f32=0.0;
let mut t14843:f32=0.0;
let mut t14844:f32=0.0;
let mut t14845:f32=0.0;
let mut t14846:f32=0.0;
let mut t14847:f32=0.0;
let mut t14848:f32=0.0;
let mut t14849:f32=0.0;
let mut t14850:f32=0.0;
let mut t14851:f32=0.0;
let mut t14852:f32=0.0;
let mut t14853:f32=0.0;
let mut t14854:f32=0.0;
let mut t14855:f32=0.0;
let mut t14856:f32=0.0;
let mut t14857:f32=0.0;
let mut t14858:f32=0.0;
let mut t14859:f32=0.0;
let mut t14860:f32=0.0;
let mut t14861:f32=0.0;
let mut t14862:f32=0.0;
let mut t14863:f32=0.0;
let mut t14864:f32=0.0;
let mut t14865:f32=0.0;
let mut t14866:f32=0.0;
let mut t14867:f32=0.0;
let mut t14868:f32=0.0;
let mut t14869:f32=0.0;
let mut t14870:f32=0.0;
let mut t14871:f32=0.0;
let mut t14872:f32=0.0;
let mut t14873:f32=0.0;
let mut t14874:f32=0.0;
let mut t14875:f32=0.0;
let mut t14876:f32=0.0;
let mut t14877:f32=0.0;
let mut t14878:f32=0.0;
let mut t14879:f32=0.0;
let mut t14880:f32=0.0;
let mut t14881:f32=0.0;
let mut t14882:f32=0.0;
let mut t14883:f32=0.0;
let mut t14884:f32=0.0;
let mut t14885:f32=0.0;
let mut t14886:f32=0.0;
let mut t14887:f32=0.0;
let mut t14888:f32=0.0;
let mut t14889:f32=0.0;
let mut t14890:f32=0.0;
let mut t14891:f32=0.0;
let mut t14892:f32=0.0;
let mut t14893:f32=0.0;
let mut t14894:f32=0.0;
let mut t14895:f32=0.0;
let mut t14896:f32=0.0;
let mut t14897:f32=0.0;
let mut t14898:f32=0.0;
let mut t14899:f32=0.0;
let mut t14900:f32=0.0;
let mut t14901:f32=0.0;
let mut t14902:f32=0.0;
let mut t14903:f32=0.0;
let mut t14904:f32=0.0;
let mut t14905:f32=0.0;
let mut t14906:f32=0.0;
let mut t14907:f32=0.0;
let mut t14908:f32=0.0;
let mut t14909:f32=0.0;
let mut t14910:f32=0.0;
let mut t14911:f32=0.0;
let mut t14912:f32=0.0;
let mut t14913:f32=0.0;
let mut t14914:f32=0.0;
let mut t14915:f32=0.0;
let mut t14916:f32=0.0;
let mut t14917:f32=0.0;
let mut t14918:f32=0.0;
let mut t14919:f32=0.0;
let mut t14920:f32=0.0;
let mut t14921:f32=0.0;
let mut t14922:f32=0.0;
let mut t14923:f32=0.0;
let mut t14924:f32=0.0;
let mut t14925:f32=0.0;
let mut t14926:f32=0.0;
let mut t14927:f32=0.0;
let mut t14928:f32=0.0;
let mut t14929:f32=0.0;
let mut t14930:f32=0.0;
let mut t14931:f32=0.0;
let mut t14932:f32=0.0;
let mut t14933:f32=0.0;
let mut t14934:f32=0.0;
let mut t14935:f32=0.0;
let mut t14936:f32=0.0;
let mut t14937:f32=0.0;
let mut t14938:f32=0.0;
let mut t14939:f32=0.0;
let mut t14940:f32=0.0;
let mut t14941:f32=0.0;
let mut t14942:f32=0.0;
let mut t14943:f32=0.0;
let mut t14944:f32=0.0;
let mut t14945:f32=0.0;
let mut t14946:f32=0.0;
let mut t14947:f32=0.0;
let mut t14948:f32=0.0;
let mut t14949:f32=0.0;
let mut t14950:f32=0.0;
let mut t14951:f32=0.0;
let mut t14952:f32=0.0;
let mut t14953:f32=0.0;
let mut t14954:f32=0.0;
let mut t14955:f32=0.0;
let mut t14956:f32=0.0;
let mut t14957:f32=0.0;
let mut t14958:f32=0.0;
let mut t14959:f32=0.0;
let mut t14960:f32=0.0;
let mut t14961:f32=0.0;
let mut t14962:f32=0.0;
let mut t14963:f32=0.0;
let mut t14964:f32=0.0;
let mut t14965:f32=0.0;
let mut t14966:f32=0.0;
let mut t14967:f32=0.0;
let mut t14968:f32=0.0;
let mut t14969:f32=0.0;
let mut t14970:f32=0.0;
let mut t14971:f32=0.0;
let mut t14972:f32=0.0;
let mut t14973:f32=0.0;
let mut t14974:f32=0.0;
let mut t14975:f32=0.0;
let mut t14976:f32=0.0;
let mut t14977:f32=0.0;
let mut t14978:f32=0.0;
let mut t14979:f32=0.0;
let mut t14980:f32=0.0;
let mut t14981:f32=0.0;
let mut t14982:f32=0.0;
let mut t14983:f32=0.0;
let mut t14984:f32=0.0;
let mut t14985:f32=0.0;
let mut t14986:f32=0.0;
let mut t14987:f32=0.0;
let mut t14988:f32=0.0;
let mut t14989:f32=0.0;
let mut t14990:f32=0.0;
let mut t14991:f32=0.0;
let mut t14992:f32=0.0;
let mut t14993:f32=0.0;
let mut t14994:f32=0.0;
let mut t14995:f32=0.0;
let mut t14996:f32=0.0;
let mut t14997:f32=0.0;
let mut t14998:f32=0.0;
let mut t14999:f32=0.0;
let mut t15000:f32=0.0;
let mut t15001:f32=0.0;
let mut t15002:f32=0.0;
let mut t15003:f32=0.0;
let mut t15004:f32=0.0;
let mut t15005:f32=0.0;
let mut t15006:f32=0.0;
let mut t15007:f32=0.0;
let mut t15008:f32=0.0;
let mut t15009:f32=0.0;
let mut t15010:f32=0.0;
let mut t15011:f32=0.0;
let mut t15012:f32=0.0;
let mut t15013:f32=0.0;
let mut t15014:f32=0.0;
let mut t15015:f32=0.0;
let mut t15016:f32=0.0;
let mut t15017:f32=0.0;
let mut t15018:f32=0.0;
let mut t15019:f32=0.0;
let mut t15020:f32=0.0;
let mut t15021:f32=0.0;
let mut t15022:f32=0.0;
let mut t15023:f32=0.0;
let mut t15024:f32=0.0;
let mut t15025:f32=0.0;
let mut t15026:f32=0.0;
let mut t15027:f32=0.0;
let mut t15028:f32=0.0;
let mut t15029:f32=0.0;
let mut t15030:f32=0.0;
let mut t15031:f32=0.0;
let mut t15032:f32=0.0;
let mut t15033:f32=0.0;
let mut t15034:f32=0.0;
let mut t15035:f32=0.0;
let mut t15036:f32=0.0;
let mut t15037:f32=0.0;
let mut t15038:f32=0.0;
let mut t15039:f32=0.0;
let mut t15040:f32=0.0;
let mut t15041:f32=0.0;
let mut t15042:f32=0.0;
let mut t15043:f32=0.0;
let mut t15044:f32=0.0;
let mut t15045:f32=0.0;
let mut t15046:f32=0.0;
let mut t15047:f32=0.0;
let mut t15048:f32=0.0;
let mut t15049:f32=0.0;
let mut t15050:f32=0.0;
let mut t15051:f32=0.0;
let mut t15052:f32=0.0;
let mut t15053:f32=0.0;
let mut t15054:f32=0.0;
let mut t15055:f32=0.0;
let mut t15056:f32=0.0;
let mut t15057:f32=0.0;
let mut t15058:f32=0.0;
let mut t15059:f32=0.0;
let mut t15060:f32=0.0;
let mut t15061:f32=0.0;
let mut t15062:f32=0.0;
let mut t15063:f32=0.0;
let mut t15064:f32=0.0;
let mut t15065:f32=0.0;
let mut t15066:f32=0.0;
let mut t15067:f32=0.0;
let mut t15068:f32=0.0;
let mut t15069:f32=0.0;
let mut t15070:f32=0.0;
let mut t15071:f32=0.0;
let mut t15072:f32=0.0;
let mut t15073:f32=0.0;
let mut t15074:f32=0.0;
let mut t15075:f32=0.0;
let mut t15076:f32=0.0;
let mut t15077:f32=0.0;
let mut t15078:f32=0.0;
let mut t15079:f32=0.0;
let mut t15080:f32=0.0;
let mut t15081:f32=0.0;
let mut t15082:f32=0.0;
let mut t15083:f32=0.0;
let mut t15084:f32=0.0;
let mut t15085:f32=0.0;
let mut t15086:f32=0.0;
let mut t15087:f32=0.0;
let mut t15088:f32=0.0;
let mut t15089:f32=0.0;
let mut t15090:f32=0.0;
let mut t15091:f32=0.0;
let mut t15092:f32=0.0;
let mut t15093:f32=0.0;
let mut t15094:f32=0.0;
let mut t15095:f32=0.0;
let mut t15096:f32=0.0;
let mut t15097:f32=0.0;
let mut t15098:f32=0.0;
let mut t15099:f32=0.0;
let mut t15100:f32=0.0;
let mut t15101:f32=0.0;
let mut t15102:f32=0.0;
let mut t15103:f32=0.0;
let mut t15104:f32=0.0;
let mut t15105:f32=0.0;
let mut t15106:f32=0.0;
let mut t15107:f32=0.0;
let mut t15108:f32=0.0;
let mut t15109:f32=0.0;
let mut t15110:f32=0.0;
let mut t15111:f32=0.0;
let mut t15112:f32=0.0;
let mut t15113:f32=0.0;
let mut t15114:f32=0.0;
let mut t15115:f32=0.0;
let mut t15116:f32=0.0;
let mut t15117:f32=0.0;
let mut t15118:f32=0.0;
let mut t15119:f32=0.0;
let mut t15120:f32=0.0;
let mut t15121:f32=0.0;
let mut t15122:f32=0.0;
let mut t15123:f32=0.0;
let mut t15124:f32=0.0;
let mut t15125:f32=0.0;
let mut t15126:f32=0.0;
let mut t15127:f32=0.0;
let mut t15128:f32=0.0;
let mut t15129:f32=0.0;
let mut t15130:f32=0.0;
let mut t15131:f32=0.0;
let mut t15132:f32=0.0;
let mut t15133:f32=0.0;
let mut t15134:f32=0.0;
let mut t15135:f32=0.0;
let mut t15136:f32=0.0;
let mut t15137:f32=0.0;
let mut t15138:f32=0.0;
let mut t15139:f32=0.0;
let mut t15140:f32=0.0;
let mut t15141:f32=0.0;
let mut t15142:f32=0.0;
let mut t15143:f32=0.0;
let mut t15144:f32=0.0;
let mut t15145:f32=0.0;
let mut t15146:f32=0.0;
let mut t15147:f32=0.0;
let mut t15148:f32=0.0;
let mut t15149:f32=0.0;
let mut t15150:f32=0.0;
let mut t15151:f32=0.0;
let mut t15152:f32=0.0;
let mut t15153:f32=0.0;
let mut t15154:f32=0.0;
let mut t15155:f32=0.0;
let mut t15156:f32=0.0;
let mut t15157:f32=0.0;
let mut t15158:f32=0.0;
let mut t15159:f32=0.0;
let mut t15160:f32=0.0;
let mut t15161:f32=0.0;
let mut t15162:f32=0.0;
let mut t15163:f32=0.0;
let mut t15164:f32=0.0;
let mut t15165:f32=0.0;
let mut t15166:f32=0.0;
let mut t15167:f32=0.0;
let mut t15168:f32=0.0;
let mut t15169:f32=0.0;
let mut t15170:f32=0.0;
let mut t15171:f32=0.0;
let mut t15172:f32=0.0;
let mut t15173:f32=0.0;
let mut t15174:f32=0.0;
let mut t15175:f32=0.0;
let mut t15176:f32=0.0;
let mut t15177:f32=0.0;
let mut t15178:f32=0.0;
let mut t15179:f32=0.0;
let mut t15180:f32=0.0;
let mut t15181:f32=0.0;
let mut t15182:f32=0.0;
let mut t15183:f32=0.0;
let mut t15184:f32=0.0;
let mut t15185:f32=0.0;
let mut t15186:f32=0.0;
let mut t15187:f32=0.0;
let mut t15188:f32=0.0;
let mut t15189:f32=0.0;
let mut t15190:f32=0.0;
let mut t15191:f32=0.0;
let mut t15192:f32=0.0;
let mut t15193:f32=0.0;
let mut t15194:f32=0.0;
let mut t15195:f32=0.0;
let mut t15196:f32=0.0;
let mut t15197:f32=0.0;
let mut t15198:f32=0.0;
let mut t15199:f32=0.0;
let mut t15200:f32=0.0;
let mut t15201:f32=0.0;
let mut t15202:f32=0.0;
let mut t15203:f32=0.0;
let mut t15204:f32=0.0;
let mut t15205:f32=0.0;
let mut t15206:f32=0.0;
let mut t15207:f32=0.0;
let mut t15208:f32=0.0;
let mut t15209:f32=0.0;
let mut t15210:f32=0.0;
let mut t15211:f32=0.0;
let mut t15212:f32=0.0;
let mut t15213:f32=0.0;
let mut t15214:f32=0.0;
let mut t15215:f32=0.0;
let mut t15216:f32=0.0;
let mut t15217:f32=0.0;
let mut t15218:f32=0.0;
let mut t15219:f32=0.0;
let mut t15220:f32=0.0;
let mut t15221:f32=0.0;
let mut t15222:f32=0.0;
let mut t15223:f32=0.0;
let mut t15224:f32=0.0;
let mut t15225:f32=0.0;
let mut t15226:f32=0.0;
let mut t15227:f32=0.0;
let mut t15228:f32=0.0;
let mut t15229:f32=0.0;
let mut t15230:f32=0.0;
let mut t15231:f32=0.0;
let mut t15232:f32=0.0;
let mut t15233:f32=0.0;
let mut t15234:f32=0.0;
let mut t15235:f32=0.0;
let mut t15236:f32=0.0;
let mut t15237:f32=0.0;
let mut t15238:f32=0.0;
let mut t15239:f32=0.0;
let mut t15240:f32=0.0;
let mut t15241:f32=0.0;
let mut t15242:f32=0.0;
let mut t15243:f32=0.0;
let mut t15244:f32=0.0;
let mut t15245:f32=0.0;
let mut t15246:f32=0.0;
let mut t15247:f32=0.0;
let mut t15248:f32=0.0;
let mut t15249:f32=0.0;
let mut t15250:f32=0.0;
let mut t15251:f32=0.0;
let mut t15252:f32=0.0;
let mut t15253:f32=0.0;
let mut t15254:f32=0.0;
let mut t15255:f32=0.0;
let mut t15256:f32=0.0;
let mut t15257:f32=0.0;
let mut t15258:f32=0.0;
let mut t15259:f32=0.0;
let mut t15260:f32=0.0;
let mut t15261:f32=0.0;
let mut t15262:f32=0.0;
let mut t15263:f32=0.0;
let mut t15264:f32=0.0;
let mut t15265:f32=0.0;
let mut t15266:f32=0.0;
let mut t15267:f32=0.0;
let mut t15268:f32=0.0;
let mut t15269:f32=0.0;
let mut t15270:f32=0.0;
let mut t15271:f32=0.0;
let mut t15272:f32=0.0;
let mut t15273:f32=0.0;
let mut t15274:f32=0.0;
let mut t15275:f32=0.0;
let mut t15276:f32=0.0;
let mut t15277:f32=0.0;
let mut t15278:f32=0.0;
let mut t15279:f32=0.0;
let mut t15280:f32=0.0;
let mut t15281:f32=0.0;
let mut t15282:f32=0.0;
let mut t15283:f32=0.0;
let mut t15284:f32=0.0;
let mut t15285:f32=0.0;
let mut t15286:f32=0.0;
let mut t15287:f32=0.0;
let mut t15288:f32=0.0;
let mut t15289:f32=0.0;
let mut t15290:f32=0.0;
let mut t15291:f32=0.0;
let mut t15292:f32=0.0;
let mut t15293:f32=0.0;
let mut t15294:f32=0.0;
let mut t15295:f32=0.0;
let mut t15296:f32=0.0;
let mut t15297:f32=0.0;
let mut t15298:f32=0.0;
let mut t15299:f32=0.0;
let mut t15300:f32=0.0;
let mut t15301:f32=0.0;
let mut t15302:f32=0.0;
let mut t15303:f32=0.0;
let mut t15304:f32=0.0;
let mut t15305:f32=0.0;
let mut t15306:f32=0.0;
let mut t15307:f32=0.0;
let mut t15308:f32=0.0;
let mut t15309:f32=0.0;
let mut t15310:f32=0.0;
let mut t15311:f32=0.0;
let mut t15312:f32=0.0;
let mut t15313:f32=0.0;
let mut t15314:f32=0.0;
let mut t15315:f32=0.0;
let mut t15316:f32=0.0;
let mut t15317:f32=0.0;
let mut t15318:f32=0.0;
let mut t15319:f32=0.0;
let mut t15320:f32=0.0;
let mut t15321:f32=0.0;
let mut t15322:f32=0.0;
let mut t15323:f32=0.0;
let mut t15324:f32=0.0;
let mut t15325:f32=0.0;
let mut t15326:f32=0.0;
let mut t15327:f32=0.0;
let mut t15328:f32=0.0;
let mut t15329:f32=0.0;
let mut t15330:f32=0.0;
let mut t15331:f32=0.0;
let mut t15332:f32=0.0;
let mut t15333:f32=0.0;
let mut t15334:f32=0.0;
let mut t15335:f32=0.0;
let mut t15336:f32=0.0;
let mut t15337:f32=0.0;
let mut t15338:f32=0.0;
let mut t15339:f32=0.0;
let mut t15340:f32=0.0;
let mut t15341:f32=0.0;
let mut t15342:f32=0.0;
let mut t15343:f32=0.0;
let mut t15344:f32=0.0;
let mut t15345:f32=0.0;
let mut t15346:f32=0.0;
let mut t15347:f32=0.0;
let mut t15348:f32=0.0;
let mut t15349:f32=0.0;
let mut t15350:f32=0.0;
let mut t15351:f32=0.0;
let mut t15352:f32=0.0;
let mut t15353:f32=0.0;
let mut t15354:f32=0.0;
let mut t15355:f32=0.0;
let mut t15356:f32=0.0;
let mut t15357:f32=0.0;
let mut t15358:f32=0.0;
let mut t15359:f32=0.0;
let mut t15360:f32=0.0;
let mut t15361:f32=0.0;
let mut t15362:f32=0.0;
let mut t15363:f32=0.0;
let mut t15364:f32=0.0;
let mut t15365:f32=0.0;
let mut t15366:f32=0.0;
let mut t15367:f32=0.0;
let mut t15368:f32=0.0;
let mut t15369:f32=0.0;
let mut t15370:f32=0.0;
let mut t15371:f32=0.0;
let mut t15372:f32=0.0;
let mut t15373:f32=0.0;
let mut t15374:f32=0.0;
let mut t15375:f32=0.0;
let mut t15376:f32=0.0;
let mut t15377:f32=0.0;
let mut t15378:f32=0.0;
let mut t15379:f32=0.0;
let mut t15380:f32=0.0;
let mut t15381:f32=0.0;
let mut t15382:f32=0.0;
let mut t15383:f32=0.0;
let mut t15384:f32=0.0;
let mut t15385:f32=0.0;
let mut t15386:f32=0.0;
let mut t15387:f32=0.0;
let mut t15388:f32=0.0;
let mut t15389:f32=0.0;
let mut t15390:f32=0.0;
let mut t15391:f32=0.0;
let mut t15392:f32=0.0;
let mut t15393:f32=0.0;
let mut t15394:f32=0.0;
let mut t15395:f32=0.0;
let mut t15396:f32=0.0;
let mut t15397:f32=0.0;
let mut t15398:f32=0.0;
let mut t15399:f32=0.0;
let mut t15400:f32=0.0;
let mut t15401:f32=0.0;
let mut t15402:f32=0.0;
let mut t15403:f32=0.0;
let mut t15404:f32=0.0;
let mut t15405:f32=0.0;
let mut t15406:bool=false;
let mut t15431:f32=0.0;
let mut t15432:f32=0.0;
let mut t15433:f32=0.0;
let mut t15434:f32=0.0;
let mut t15435:f32=0.0;
let mut t15436:bool=false;
let mut t15461:f32=0.0;
let mut t15462:f32=0.0;
let mut t15463:f32=0.0;
let mut t15464:f32=0.0;
let mut t15465:f32=0.0;
let mut t15466:bool=false;
let mut t15491:f32=0.0;
let mut t15492:f32=0.0;
let mut t15493:f32=0.0;
let mut t15494:f32=0.0;
let mut t15495:f32=0.0;
let mut t15496:bool=false;
let mut t15521:f32=0.0;
let mut t15522:f32=0.0;
let mut t15523:f32=0.0;
let mut t15524:f32=0.0;
let mut t15525:f32=0.0;
let mut t15526:bool=false;
let mut t15551:f32=0.0;
let mut t15552:f32=0.0;
let mut t15553:f32=0.0;
let mut t15554:f32=0.0;
let mut t15555:f32=0.0;
let mut t15556:bool=false;
let mut t15581:f32=0.0;
let mut t15582:f32=0.0;
let mut t15583:f32=0.0;
let mut t15584:f32=0.0;
let mut t15585:f32=0.0;
let mut t15586:bool=false;
let mut t15611:f32=0.0;
let mut t15612:f32=0.0;
let mut t15613:f32=0.0;
let mut t15614:f32=0.0;
let mut t15615:f32=0.0;
let mut t15616:bool=false;
let mut t15641:f32=0.0;
let mut t15642:f32=0.0;
let mut t15643:f32=0.0;
let mut t15644:f32=0.0;
let mut t15645:f32=0.0;
let mut t15646:bool=false;
let mut t15671:f32=0.0;
let mut t15672:f32=0.0;
let mut t15673:f32=0.0;
let mut t15674:f32=0.0;
let mut t15675:f32=0.0;
let mut t15676:bool=false;
let mut t15701:f32=0.0;
let mut t15702:f32=0.0;
let mut t15703:f32=0.0;
let mut t15704:f32=0.0;
let mut t15705:f32=0.0;
let mut t15706:bool=false;
let mut t15731:f32=0.0;
let mut t15732:f32=0.0;
let mut t15733:f32=0.0;
let mut t15734:f32=0.0;
let mut t15735:f32=0.0;
let mut t15736:bool=false;
let mut t15761:f32=0.0;
let mut t15762:f32=0.0;
let mut t15763:f32=0.0;
let mut t15764:f32=0.0;
let mut t15765:f32=0.0;
let mut t15766:bool=false;
let mut t15791:f32=0.0;
let mut t15792:f32=0.0;
let mut t15793:f32=0.0;
let mut t15794:f32=0.0;
let mut t15795:f32=0.0;
let mut t15796:bool=false;
let mut t15821:f32=0.0;
let mut t15822:f32=0.0;
let mut t15823:f32=0.0;
let mut t15824:f32=0.0;
let mut t15825:f32=0.0;
let mut t15826:bool=false;
let mut t15851:f32=0.0;
let mut t15852:f32=0.0;
let mut t15853:f32=0.0;
let mut t15854:f32=0.0;
let mut t15855:f32=0.0;
let mut t15856:bool=false;
t14091 = terrain.height(origin[0], origin[2]);
t14092 = (axis[0] * 1.0_f32);
t14093 = (axis[1] * 0.0_f32);
t14094 = (0.0_f32 * axis[0]);
t14095 = (0.0_f32 * axis[1]);
t14096 = (t14093 - t14092);
t14097 = (axis[2] * 1.0_f32);
t14098 = (axis[2] * 0.0_f32);
t14099 = (t14097 - t14095);
t14100 = (t14094 - t14098);
t14101 = (t14099 * t14099);
t14102 = (t14100 * t14100);
t14103 = (t14102 + t14101);
t14104 = (t14096 * t14096);
t14105 = (t14103 + t14104);
t14106 = sqrt(t14105);
t14107 = (t14106 + 0.0010000000474974513_f32);
t14108 = (t14099 / t14107);
t14109 = (t14100 / t14107);
t14110 = (t14096 / t14107);
t14111 = (t14109 * axis[0]);
t14112 = (t14108 * axis[1]);
t14113 = (t14108 * axis[2]);
t14114 = (t14109 * axis[2]);
t14115 = (t14111 - t14112);
t14116 = (t14110 * axis[1]);
t14117 = (t14110 * axis[0]);
t14118 = (t14116 - t14114);
t14119 = (t14113 - t14117);
t14120 = (t14108 * 1.0_f32);
t14121 = (t14109 * 1.0_f32);
t14122 = (t14110 * 1.0_f32);
t14123 = (axis[0] * 20.0_f32);
t14124 = (axis[1] * 20.0_f32);
t14125 = (axis[2] * 20.0_f32);
t14126 = (t14123 + origin[0]);
t14127 = (t14124 + t14091);
t14128 = (t14125 + origin[2]);
t14129 = (t14120 + t14126);
t14130 = (t14121 + t14127);
t14131 = (t14122 + t14128);
t14132 = (t14108 * 1.0_f32);
t14133 = (t14109 * 1.0_f32);
t14134 = (t14110 * 1.0_f32);
t14135 = (axis[0] * 20.0_f32);
t14136 = (axis[1] * 20.0_f32);
t14137 = (axis[2] * 20.0_f32);
t14138 = (t14135 + origin[0]);
t14139 = (t14136 + t14091);
t14140 = (t14137 + origin[2]);
t14141 = (t14138 - t14132);
t14142 = (t14139 - t14133);
t14143 = (t14140 - t14134);
t14144 = (t14108 * 1.0_f32);
t14145 = (t14109 * 1.0_f32);
t14146 = (t14110 * 1.0_f32);
t14147 = (axis[0] * 20.0_f32);
t14148 = (axis[1] * 20.0_f32);
t14149 = (axis[2] * 20.0_f32);
t14150 = (origin[0] - t14147);
t14151 = (t14091 - t14148);
t14152 = (origin[2] - t14149);
t14153 = (t14144 + t14150);
t14154 = (t14145 + t14151);
t14155 = (t14146 + t14152);
t14156 = (t14108 * 1.0_f32);
t14157 = (t14109 * 1.0_f32);
t14158 = (t14110 * 1.0_f32);
t14159 = (axis[0] * 20.0_f32);
t14160 = (axis[1] * 20.0_f32);
t14161 = (axis[2] * 20.0_f32);
t14162 = (origin[0] - t14159);
t14163 = (t14091 - t14160);
t14164 = (origin[2] - t14161);
t14165 = (t14162 - t14156);
t14166 = (t14163 - t14157);
t14167 = (t14164 - t14158);
t14168 = (t14129 - 0.0_f32);
t14169 = (t14130 - 0.0_f32);
t14170 = (t14131 - 0.0_f32);
t14171 = (t14169 * 0.0_f32);
t14172 = (t14168 * 0.0_f32);
t14173 = (t14172 + t14171);
t14174 = (t14170 * 0.0_f32);
t14175 = (t14173 + t14174);
t14176 = !((t14175 > 9.999999747378752e-05_f32));
if t14176 {
} else {
}
t14201 = (t14141 - 0.0_f32);
t14202 = (t14142 - 0.0_f32);
t14203 = (t14143 - 0.0_f32);
t14204 = (t14202 * 0.0_f32);
t14205 = (t14201 * 0.0_f32);
t14206 = (t14205 + t14204);
t14207 = (t14203 * 0.0_f32);
t14208 = (t14206 + t14207);
t14209 = !((t14208 > 9.999999747378752e-05_f32));
if t14209 {
} else {
}
t14234 = (t14153 - 0.0_f32);
t14235 = (t14154 - 0.0_f32);
t14236 = (t14155 - 0.0_f32);
t14237 = (t14235 * 0.0_f32);
t14238 = (t14234 * 0.0_f32);
t14239 = (t14238 + t14237);
t14240 = (t14236 * 0.0_f32);
t14241 = (t14239 + t14240);
t14242 = !((t14241 > 9.999999747378752e-05_f32));
if t14242 {
} else {
}
t14267 = (t14165 - 0.0_f32);
t14268 = (t14166 - 0.0_f32);
t14269 = (t14167 - 0.0_f32);
t14270 = (t14268 * 0.0_f32);
t14271 = (t14267 * 0.0_f32);
t14272 = (t14271 + t14270);
t14273 = (t14269 * 0.0_f32);
t14274 = (t14272 + t14273);
t14275 = !((t14274 > 9.999999747378752e-05_f32));
if t14275 {
} else {
}
t14300 = (axis[0] * 10.0_f32);
t14301 = (axis[1] * 10.0_f32);
t14302 = (axis[2] * 10.0_f32);
t14303 = (t14118 * 1.5_f32);
t14304 = (t14119 * 1.5_f32);
t14305 = (t14115 * 1.5_f32);
t14306 = (t14108 * 1.0_f32);
t14307 = (t14109 * 1.0_f32);
t14308 = (t14110 * 1.0_f32);
t14309 = (t14118 * 7.0_f32);
t14310 = (t14119 * 7.0_f32);
t14311 = (t14115 * 7.0_f32);
t14312 = (t14309 + origin[0]);
t14313 = (t14310 + t14091);
t14314 = (t14311 + origin[2]);
out.push(Primitive{kind,shape:"box".into(),color:184,points:vec![[t14312, t14313, t14314], [t14306, t14307, t14308], [t14303, t14304, t14305], [t14300, t14301, t14302]]});
t14315 = (axis[0] * 0.10000000149011612_f32);
t14316 = (axis[1] * 0.10000000149011612_f32);
t14317 = (axis[2] * 0.10000000149011612_f32);
t14318 = (t14118 * 5.5_f32);
t14319 = (t14119 * 5.5_f32);
t14320 = (t14115 * 5.5_f32);
t14321 = (t14108 * 0.10000000149011612_f32);
t14322 = (t14109 * 0.10000000149011612_f32);
t14323 = (t14110 * 0.10000000149011612_f32);
t14324 = (t14108 * 0.8999999761581421_f32);
t14325 = (t14109 * 0.8999999761581421_f32);
t14326 = (t14110 * 0.8999999761581421_f32);
t14327 = (axis[0] * 10.0_f32);
t14328 = (axis[1] * 10.0_f32);
t14329 = (axis[2] * 10.0_f32);
t14330 = (origin[0] - t14327);
t14331 = (t14091 - t14328);
t14332 = (origin[2] - t14329);
t14333 = (t14330 - t14324);
t14334 = (t14331 - t14325);
t14335 = (t14332 - t14326);
out.push(Primitive{kind,shape:"box".into(),color:1,points:vec![[t14333, t14334, t14335], [t14321, t14322, t14323], [t14318, t14319, t14320], [t14315, t14316, t14317]]});
t14336 = (axis[0] * 0.10000000149011612_f32);
t14337 = (axis[1] * 0.10000000149011612_f32);
t14338 = (axis[2] * 0.10000000149011612_f32);
t14339 = (t14118 * 5.5_f32);
t14340 = (t14119 * 5.5_f32);
t14341 = (t14115 * 5.5_f32);
t14342 = (t14108 * 0.10000000149011612_f32);
t14343 = (t14109 * 0.10000000149011612_f32);
t14344 = (t14110 * 0.10000000149011612_f32);
t14345 = (t14108 * 0.8999999761581421_f32);
t14346 = (t14109 * 0.8999999761581421_f32);
t14347 = (t14110 * 0.8999999761581421_f32);
t14348 = (axis[0] * 10.0_f32);
t14349 = (axis[1] * 10.0_f32);
t14350 = (axis[2] * 10.0_f32);
t14351 = (origin[0] - t14348);
t14352 = (t14091 - t14349);
t14353 = (origin[2] - t14350);
t14354 = (t14345 + t14351);
t14355 = (t14346 + t14352);
t14356 = (t14347 + t14353);
out.push(Primitive{kind,shape:"box".into(),color:1,points:vec![[t14354, t14355, t14356], [t14342, t14343, t14344], [t14339, t14340, t14341], [t14336, t14337, t14338]]});
t14357 = (axis[0] * 0.10000000149011612_f32);
t14358 = (axis[1] * 0.10000000149011612_f32);
t14359 = (axis[2] * 0.10000000149011612_f32);
t14360 = (t14118 * 5.5_f32);
t14361 = (t14119 * 5.5_f32);
t14362 = (t14115 * 5.5_f32);
t14363 = (t14108 * 0.10000000149011612_f32);
t14364 = (t14109 * 0.10000000149011612_f32);
t14365 = (t14110 * 0.10000000149011612_f32);
t14366 = (t14108 * 0.8999999761581421_f32);
t14367 = (t14109 * 0.8999999761581421_f32);
t14368 = (t14110 * 0.8999999761581421_f32);
t14369 = (axis[0] * 10.0_f32);
t14370 = (axis[1] * 10.0_f32);
t14371 = (axis[2] * 10.0_f32);
t14372 = (t14369 + origin[0]);
t14373 = (t14370 + t14091);
t14374 = (t14371 + origin[2]);
t14375 = (t14372 - t14366);
t14376 = (t14373 - t14367);
t14377 = (t14374 - t14368);
out.push(Primitive{kind,shape:"box".into(),color:1,points:vec![[t14375, t14376, t14377], [t14363, t14364, t14365], [t14360, t14361, t14362], [t14357, t14358, t14359]]});
t14378 = (axis[0] * 0.10000000149011612_f32);
t14379 = (axis[1] * 0.10000000149011612_f32);
t14380 = (axis[2] * 0.10000000149011612_f32);
t14381 = (t14118 * 5.5_f32);
t14382 = (t14119 * 5.5_f32);
t14383 = (t14115 * 5.5_f32);
t14384 = (t14108 * 0.10000000149011612_f32);
t14385 = (t14109 * 0.10000000149011612_f32);
t14386 = (t14110 * 0.10000000149011612_f32);
t14387 = (t14108 * 0.8999999761581421_f32);
t14388 = (t14109 * 0.8999999761581421_f32);
t14389 = (t14110 * 0.8999999761581421_f32);
t14390 = (axis[0] * 10.0_f32);
t14391 = (axis[1] * 10.0_f32);
t14392 = (axis[2] * 10.0_f32);
t14393 = (t14390 + origin[0]);
t14394 = (t14391 + t14091);
t14395 = (t14392 + origin[2]);
t14396 = (t14387 + t14393);
t14397 = (t14388 + t14394);
t14398 = (t14389 + t14395);
out.push(Primitive{kind,shape:"box".into(),color:1,points:vec![[t14396, t14397, t14398], [t14384, t14385, t14386], [t14381, t14382, t14383], [t14378, t14379, t14380]]});
t14399 = (t14108 * 1.0_f32);
t14400 = (t14109 * 1.0_f32);
t14401 = (t14110 * 1.0_f32);
t14402 = (t14118 * 3.0_f32);
t14403 = (t14119 * 3.0_f32);
t14404 = (t14115 * 3.0_f32);
t14405 = (axis[0] * 20.0_f32);
t14406 = (axis[1] * 20.0_f32);
t14407 = (axis[2] * 20.0_f32);
t14408 = (origin[0] - t14405);
t14409 = (t14091 - t14406);
t14410 = (origin[2] - t14407);
t14411 = (t14402 + t14408);
t14412 = (t14403 + t14409);
t14413 = (t14404 + t14410);
t14414 = (t14399 + t14411);
t14415 = (t14400 + t14412);
t14416 = (t14401 + t14413);
t14417 = (t14414 - 0.0_f32);
t14418 = (t14415 - 0.0_f32);
t14419 = (t14416 - 0.0_f32);
t14420 = (t14108 * 1.0_f32);
t14421 = (t14109 * 1.0_f32);
t14422 = (t14110 * 1.0_f32);
t14423 = (t14118 * 8.5_f32);
t14424 = (t14119 * 8.5_f32);
t14425 = (t14115 * 8.5_f32);
t14426 = (axis[0] * 10.0_f32);
t14427 = (axis[1] * 10.0_f32);
t14428 = (axis[2] * 10.0_f32);
t14429 = (origin[0] - t14426);
t14430 = (t14091 - t14427);
t14431 = (origin[2] - t14428);
t14432 = (t14423 + t14429);
t14433 = (t14424 + t14430);
t14434 = (t14425 + t14431);
t14435 = (t14420 + t14432);
t14436 = (t14421 + t14433);
t14437 = (t14422 + t14434);
t14438 = (t14435 - 0.0_f32);
t14439 = (t14436 - 0.0_f32);
t14440 = (t14437 - 0.0_f32);
t14441 = (t14108 * 1.0_f32);
t14442 = (t14109 * 1.0_f32);
t14443 = (t14110 * 1.0_f32);
t14444 = (t14118 * 5.5_f32);
t14445 = (t14119 * 5.5_f32);
t14446 = (t14115 * 5.5_f32);
t14447 = (axis[0] * 10.0_f32);
t14448 = (axis[1] * 10.0_f32);
t14449 = (axis[2] * 10.0_f32);
t14450 = (origin[0] - t14447);
t14451 = (t14091 - t14448);
t14452 = (origin[2] - t14449);
t14453 = (t14444 + t14450);
t14454 = (t14445 + t14451);
t14455 = (t14446 + t14452);
t14456 = (t14441 + t14453);
t14457 = (t14442 + t14454);
t14458 = (t14443 + t14455);
t14459 = (t14456 - 0.0_f32);
t14460 = (t14457 - 0.0_f32);
t14461 = (t14458 - 0.0_f32);
t14462 = (t14108 * 1.0_f32);
t14463 = (t14109 * 1.0_f32);
t14464 = (t14110 * 1.0_f32);
t14465 = (axis[0] * 20.0_f32);
t14466 = (axis[1] * 20.0_f32);
t14467 = (axis[2] * 20.0_f32);
t14468 = (origin[0] - t14465);
t14469 = (t14091 - t14466);
t14470 = (origin[2] - t14467);
t14471 = (t14462 + t14468);
t14472 = (t14463 + t14469);
t14473 = (t14464 + t14470);
t14474 = (t14471 - 0.0_f32);
t14475 = (t14472 - 0.0_f32);
t14476 = (t14473 - 0.0_f32);
t14477 = (t14108 * 1.0_f32);
t14478 = (t14109 * 1.0_f32);
t14479 = (t14110 * 1.0_f32);
t14480 = (t14118 * 3.0_f32);
t14481 = (t14119 * 3.0_f32);
t14482 = (t14115 * 3.0_f32);
t14483 = (axis[0] * 20.0_f32);
t14484 = (axis[1] * 20.0_f32);
t14485 = (axis[2] * 20.0_f32);
t14486 = (origin[0] - t14483);
t14487 = (t14091 - t14484);
t14488 = (origin[2] - t14485);
t14489 = (t14480 + t14486);
t14490 = (t14481 + t14487);
t14491 = (t14482 + t14488);
t14492 = (t14489 - t14477);
t14493 = (t14490 - t14478);
t14494 = (t14491 - t14479);
t14495 = (t14492 - 0.0_f32);
t14496 = (t14493 - 0.0_f32);
t14497 = (t14494 - 0.0_f32);
t14498 = (t14108 * 1.0_f32);
t14499 = (t14109 * 1.0_f32);
t14500 = (t14110 * 1.0_f32);
t14501 = (t14118 * 8.5_f32);
t14502 = (t14119 * 8.5_f32);
t14503 = (t14115 * 8.5_f32);
t14504 = (axis[0] * 10.0_f32);
t14505 = (axis[1] * 10.0_f32);
t14506 = (axis[2] * 10.0_f32);
t14507 = (origin[0] - t14504);
t14508 = (t14091 - t14505);
t14509 = (origin[2] - t14506);
t14510 = (t14501 + t14507);
t14511 = (t14502 + t14508);
t14512 = (t14503 + t14509);
t14513 = (t14510 - t14498);
t14514 = (t14511 - t14499);
t14515 = (t14512 - t14500);
t14516 = (t14513 - 0.0_f32);
t14517 = (t14514 - 0.0_f32);
t14518 = (t14515 - 0.0_f32);
t14519 = (t14108 * 1.0_f32);
t14520 = (t14109 * 1.0_f32);
t14521 = (t14110 * 1.0_f32);
t14522 = (t14118 * 5.5_f32);
t14523 = (t14119 * 5.5_f32);
t14524 = (t14115 * 5.5_f32);
t14525 = (axis[0] * 10.0_f32);
t14526 = (axis[1] * 10.0_f32);
t14527 = (axis[2] * 10.0_f32);
t14528 = (origin[0] - t14525);
t14529 = (t14091 - t14526);
t14530 = (origin[2] - t14527);
t14531 = (t14522 + t14528);
t14532 = (t14523 + t14529);
t14533 = (t14524 + t14530);
t14534 = (t14531 - t14519);
t14535 = (t14532 - t14520);
t14536 = (t14533 - t14521);
t14537 = (t14534 - 0.0_f32);
t14538 = (t14535 - 0.0_f32);
t14539 = (t14536 - 0.0_f32);
t14540 = (t14108 * 1.0_f32);
t14541 = (t14109 * 1.0_f32);
t14542 = (t14110 * 1.0_f32);
t14543 = (axis[0] * 20.0_f32);
t14544 = (axis[1] * 20.0_f32);
t14545 = (axis[2] * 20.0_f32);
t14546 = (origin[0] - t14543);
t14547 = (t14091 - t14544);
t14548 = (origin[2] - t14545);
t14549 = (t14546 - t14540);
t14550 = (t14547 - t14541);
t14551 = (t14548 - t14542);
t14552 = (t14549 - 0.0_f32);
t14553 = (t14550 - 0.0_f32);
t14554 = (t14551 - 0.0_f32);
t14555 = (t14108 * 1.0_f32);
t14556 = (t14109 * 1.0_f32);
t14557 = (t14110 * 1.0_f32);
t14558 = (t14118 * 3.0_f32);
t14559 = (t14119 * 3.0_f32);
t14560 = (t14115 * 3.0_f32);
t14561 = (axis[0] * 20.0_f32);
t14562 = (axis[1] * 20.0_f32);
t14563 = (axis[2] * 20.0_f32);
t14564 = (t14561 + origin[0]);
t14565 = (t14562 + t14091);
t14566 = (t14563 + origin[2]);
t14567 = (t14558 + t14564);
t14568 = (t14559 + t14565);
t14569 = (t14560 + t14566);
t14570 = (t14555 + t14567);
t14571 = (t14556 + t14568);
t14572 = (t14557 + t14569);
t14573 = (t14570 - 0.0_f32);
t14574 = (t14571 - 0.0_f32);
t14575 = (t14572 - 0.0_f32);
t14576 = (t14108 * 1.0_f32);
t14577 = (t14109 * 1.0_f32);
t14578 = (t14110 * 1.0_f32);
t14579 = (t14118 * 8.5_f32);
t14580 = (t14119 * 8.5_f32);
t14581 = (t14115 * 8.5_f32);
t14582 = (axis[0] * 10.0_f32);
t14583 = (axis[1] * 10.0_f32);
t14584 = (axis[2] * 10.0_f32);
t14585 = (t14582 + origin[0]);
t14586 = (t14583 + t14091);
t14587 = (t14584 + origin[2]);
t14588 = (t14579 + t14585);
t14589 = (t14580 + t14586);
t14590 = (t14581 + t14587);
t14591 = (t14576 + t14588);
t14592 = (t14577 + t14589);
t14593 = (t14578 + t14590);
t14594 = (t14591 - 0.0_f32);
t14595 = (t14592 - 0.0_f32);
t14596 = (t14593 - 0.0_f32);
t14597 = (t14108 * 1.0_f32);
t14598 = (t14109 * 1.0_f32);
t14599 = (t14110 * 1.0_f32);
t14600 = (t14118 * 5.5_f32);
t14601 = (t14119 * 5.5_f32);
t14602 = (t14115 * 5.5_f32);
t14603 = (axis[0] * 10.0_f32);
t14604 = (axis[1] * 10.0_f32);
t14605 = (axis[2] * 10.0_f32);
t14606 = (t14603 + origin[0]);
t14607 = (t14604 + t14091);
t14608 = (t14605 + origin[2]);
t14609 = (t14600 + t14606);
t14610 = (t14601 + t14607);
t14611 = (t14602 + t14608);
t14612 = (t14597 + t14609);
t14613 = (t14598 + t14610);
t14614 = (t14599 + t14611);
t14615 = (t14612 - 0.0_f32);
t14616 = (t14613 - 0.0_f32);
t14617 = (t14614 - 0.0_f32);
t14618 = (t14108 * 1.0_f32);
t14619 = (t14109 * 1.0_f32);
t14620 = (t14110 * 1.0_f32);
t14621 = (axis[0] * 20.0_f32);
t14622 = (axis[1] * 20.0_f32);
t14623 = (axis[2] * 20.0_f32);
t14624 = (t14621 + origin[0]);
t14625 = (t14622 + t14091);
t14626 = (t14623 + origin[2]);
t14627 = (t14618 + t14624);
t14628 = (t14619 + t14625);
t14629 = (t14620 + t14626);
t14630 = (t14627 - 0.0_f32);
t14631 = (t14628 - 0.0_f32);
t14632 = (t14629 - 0.0_f32);
t14633 = (t14108 * 1.0_f32);
t14634 = (t14109 * 1.0_f32);
t14635 = (t14110 * 1.0_f32);
t14636 = (t14118 * 3.0_f32);
t14637 = (t14119 * 3.0_f32);
t14638 = (t14115 * 3.0_f32);
t14639 = (axis[0] * 20.0_f32);
t14640 = (axis[1] * 20.0_f32);
t14641 = (axis[2] * 20.0_f32);
t14642 = (t14639 + origin[0]);
t14643 = (t14640 + t14091);
t14644 = (t14641 + origin[2]);
t14645 = (t14636 + t14642);
t14646 = (t14637 + t14643);
t14647 = (t14638 + t14644);
t14648 = (t14645 - t14633);
t14649 = (t14646 - t14634);
t14650 = (t14647 - t14635);
t14651 = (t14648 - 0.0_f32);
t14652 = (t14649 - 0.0_f32);
t14653 = (t14650 - 0.0_f32);
t14654 = (t14108 * 1.0_f32);
t14655 = (t14109 * 1.0_f32);
t14656 = (t14110 * 1.0_f32);
t14657 = (t14118 * 8.5_f32);
t14658 = (t14119 * 8.5_f32);
t14659 = (t14115 * 8.5_f32);
t14660 = (axis[0] * 10.0_f32);
t14661 = (axis[1] * 10.0_f32);
t14662 = (axis[2] * 10.0_f32);
t14663 = (t14660 + origin[0]);
t14664 = (t14661 + t14091);
t14665 = (t14662 + origin[2]);
t14666 = (t14657 + t14663);
t14667 = (t14658 + t14664);
t14668 = (t14659 + t14665);
t14669 = (t14666 - t14654);
t14670 = (t14667 - t14655);
t14671 = (t14668 - t14656);
t14672 = (t14669 - 0.0_f32);
t14673 = (t14670 - 0.0_f32);
t14674 = (t14671 - 0.0_f32);
t14675 = (t14108 * 1.0_f32);
t14676 = (t14109 * 1.0_f32);
t14677 = (t14110 * 1.0_f32);
t14678 = (t14118 * 5.5_f32);
t14679 = (t14119 * 5.5_f32);
t14680 = (t14115 * 5.5_f32);
t14681 = (axis[0] * 10.0_f32);
t14682 = (axis[1] * 10.0_f32);
t14683 = (axis[2] * 10.0_f32);
t14684 = (t14681 + origin[0]);
t14685 = (t14682 + t14091);
t14686 = (t14683 + origin[2]);
t14687 = (t14678 + t14684);
t14688 = (t14679 + t14685);
t14689 = (t14680 + t14686);
t14690 = (t14687 - t14675);
t14691 = (t14688 - t14676);
t14692 = (t14689 - t14677);
t14693 = (t14690 - 0.0_f32);
t14694 = (t14691 - 0.0_f32);
t14695 = (t14692 - 0.0_f32);
t14696 = (t14108 * 1.0_f32);
t14697 = (t14109 * 1.0_f32);
t14698 = (t14110 * 1.0_f32);
t14699 = (axis[0] * 20.0_f32);
t14700 = (axis[1] * 20.0_f32);
t14701 = (axis[2] * 20.0_f32);
t14702 = (t14699 + origin[0]);
t14703 = (t14700 + t14091);
t14704 = (t14701 + origin[2]);
t14705 = (t14702 - t14696);
t14706 = (t14703 - t14697);
t14707 = (t14704 - t14698);
t14708 = (t14705 - 0.0_f32);
t14709 = (t14706 - 0.0_f32);
t14710 = (t14707 - 0.0_f32);
t14711 = (axis[0] * 8.0_f32);
t14712 = (axis[1] * 8.0_f32);
t14713 = (axis[2] * 8.0_f32);
t14714 = (t14118 * 1.100000023841858_f32);
t14715 = (t14119 * 1.100000023841858_f32);
t14716 = (t14115 * 1.100000023841858_f32);
t14717 = (t14108 * 0.009999999776482582_f32);
t14718 = (t14109 * 0.009999999776482582_f32);
t14719 = (t14110 * 0.009999999776482582_f32);
t14720 = (t14108 * 1.0099999904632568_f32);
t14721 = (t14109 * 1.0099999904632568_f32);
t14722 = (t14110 * 1.0099999904632568_f32);
t14723 = (t14118 * 7.0_f32);
t14724 = (t14119 * 7.0_f32);
t14725 = (t14115 * 7.0_f32);
t14726 = (t14723 + origin[0]);
t14727 = (t14724 + t14091);
t14728 = (t14725 + origin[2]);
t14729 = (t14720 + t14726);
t14730 = (t14721 + t14727);
t14731 = (t14722 + t14728);
out.push(Primitive{kind,shape:"box".into(),color:105,points:vec![[t14729, t14730, t14731], [t14717, t14718, t14719], [t14714, t14715, t14716], [t14711, t14712, t14713]]});
t14732 = (axis[0] * 1.7999999523162842_f32);
t14733 = (axis[1] * 1.7999999523162842_f32);
t14734 = (axis[2] * 1.7999999523162842_f32);
t14735 = (t14118 * 0.4000000059604645_f32);
t14736 = (t14119 * 0.4000000059604645_f32);
t14737 = (t14115 * 0.4000000059604645_f32);
t14738 = (t14108 * 0.009999999776482582_f32);
t14739 = (t14109 * 0.009999999776482582_f32);
t14740 = (t14110 * 0.009999999776482582_f32);
t14741 = (axis[0] * 5.800000190734863_f32);
t14742 = (axis[1] * 5.800000190734863_f32);
t14743 = (axis[2] * 5.800000190734863_f32);
t14744 = (t14108 * 1.0199999809265137_f32);
t14745 = (t14109 * 1.0199999809265137_f32);
t14746 = (t14110 * 1.0199999809265137_f32);
t14747 = (t14118 * 7.25_f32);
t14748 = (t14119 * 7.25_f32);
t14749 = (t14115 * 7.25_f32);
t14750 = (t14747 + origin[0]);
t14751 = (t14748 + t14091);
t14752 = (t14749 + origin[2]);
t14753 = (t14744 + t14750);
t14754 = (t14745 + t14751);
t14755 = (t14746 + t14752);
t14756 = (t14753 - t14741);
t14757 = (t14754 - t14742);
t14758 = (t14755 - t14743);
out.push(Primitive{kind,shape:"box".into(),color:115,points:vec![[t14756, t14757, t14758], [t14738, t14739, t14740], [t14735, t14736, t14737], [t14732, t14733, t14734]]});
t14759 = (axis[0] * 0.30000001192092896_f32);
t14760 = (axis[1] * 0.30000001192092896_f32);
t14761 = (axis[2] * 0.30000001192092896_f32);
t14762 = (t14118 * 0.800000011920929_f32);
t14763 = (t14119 * 0.800000011920929_f32);
t14764 = (t14115 * 0.800000011920929_f32);
t14765 = (t14108 * 0.009999999776482582_f32);
t14766 = (t14109 * 0.009999999776482582_f32);
t14767 = (t14110 * 0.009999999776482582_f32);
t14768 = (axis[0] * 3.0_f32);
t14769 = (axis[1] * 3.0_f32);
t14770 = (axis[2] * 3.0_f32);
t14771 = (t14108 * 1.0299999713897705_f32);
t14772 = (t14109 * 1.0299999713897705_f32);
t14773 = (t14110 * 1.0299999713897705_f32);
t14774 = (t14118 * 7.0_f32);
t14775 = (t14119 * 7.0_f32);
t14776 = (t14115 * 7.0_f32);
t14777 = (t14774 + origin[0]);
t14778 = (t14775 + t14091);
t14779 = (t14776 + origin[2]);
t14780 = (t14771 + t14777);
t14781 = (t14772 + t14778);
t14782 = (t14773 + t14779);
t14783 = (t14780 - t14768);
t14784 = (t14781 - t14769);
t14785 = (t14782 - t14770);
out.push(Primitive{kind,shape:"box".into(),color:1,points:vec![[t14783, t14784, t14785], [t14765, t14766, t14767], [t14762, t14763, t14764], [t14759, t14760, t14761]]});
t14786 = (axis[0] * 0.2800000011920929_f32);
t14787 = (axis[1] * 0.2800000011920929_f32);
t14788 = (axis[2] * 0.2800000011920929_f32);
t14789 = (t14118 * 0.800000011920929_f32);
t14790 = (t14119 * 0.800000011920929_f32);
t14791 = (t14115 * 0.800000011920929_f32);
t14792 = (t14108 * 0.009999999776482582_f32);
t14793 = (t14109 * 0.009999999776482582_f32);
t14794 = (t14110 * 0.009999999776482582_f32);
t14795 = (axis[0] * 2.0_f32);
t14796 = (axis[1] * 2.0_f32);
t14797 = (axis[2] * 2.0_f32);
t14798 = (t14108 * 1.0299999713897705_f32);
t14799 = (t14109 * 1.0299999713897705_f32);
t14800 = (t14110 * 1.0299999713897705_f32);
t14801 = (t14118 * 7.0_f32);
t14802 = (t14119 * 7.0_f32);
t14803 = (t14115 * 7.0_f32);
t14804 = (t14801 + origin[0]);
t14805 = (t14802 + t14091);
t14806 = (t14803 + origin[2]);
t14807 = (t14798 + t14804);
t14808 = (t14799 + t14805);
t14809 = (t14800 + t14806);
t14810 = (t14807 - t14795);
t14811 = (t14808 - t14796);
t14812 = (t14809 - t14797);
out.push(Primitive{kind,shape:"box".into(),color:1,points:vec![[t14810, t14811, t14812], [t14792, t14793, t14794], [t14789, t14790, t14791], [t14786, t14787, t14788]]});
t14813 = (axis[0] * 0.25999999046325684_f32);
t14814 = (axis[1] * 0.25999999046325684_f32);
t14815 = (axis[2] * 0.25999999046325684_f32);
t14816 = (t14118 * 0.800000011920929_f32);
t14817 = (t14119 * 0.800000011920929_f32);
t14818 = (t14115 * 0.800000011920929_f32);
t14819 = (t14108 * 0.009999999776482582_f32);
t14820 = (t14109 * 0.009999999776482582_f32);
t14821 = (t14110 * 0.009999999776482582_f32);
t14822 = (axis[0] * 1.0_f32);
t14823 = (axis[1] * 1.0_f32);
t14824 = (axis[2] * 1.0_f32);
t14825 = (t14108 * 1.0299999713897705_f32);
t14826 = (t14109 * 1.0299999713897705_f32);
t14827 = (t14110 * 1.0299999713897705_f32);
t14828 = (t14118 * 7.0_f32);
t14829 = (t14119 * 7.0_f32);
t14830 = (t14115 * 7.0_f32);
t14831 = (t14828 + origin[0]);
t14832 = (t14829 + t14091);
t14833 = (t14830 + origin[2]);
t14834 = (t14825 + t14831);
t14835 = (t14826 + t14832);
t14836 = (t14827 + t14833);
t14837 = (t14834 - t14822);
t14838 = (t14835 - t14823);
t14839 = (t14836 - t14824);
out.push(Primitive{kind,shape:"box".into(),color:1,points:vec![[t14837, t14838, t14839], [t14819, t14820, t14821], [t14816, t14817, t14818], [t14813, t14814, t14815]]});
t14840 = (axis[0] * 0.23999999463558197_f32);
t14841 = (axis[1] * 0.23999999463558197_f32);
t14842 = (axis[2] * 0.23999999463558197_f32);
t14843 = (t14118 * 0.800000011920929_f32);
t14844 = (t14119 * 0.800000011920929_f32);
t14845 = (t14115 * 0.800000011920929_f32);
t14846 = (t14108 * 0.009999999776482582_f32);
t14847 = (t14109 * 0.009999999776482582_f32);
t14848 = (t14110 * 0.009999999776482582_f32);
t14849 = (axis[0] * 0.0_f32);
t14850 = (axis[1] * 0.0_f32);
t14851 = (axis[2] * 0.0_f32);
t14852 = (t14108 * 1.0299999713897705_f32);
t14853 = (t14109 * 1.0299999713897705_f32);
t14854 = (t14110 * 1.0299999713897705_f32);
t14855 = (t14118 * 7.0_f32);
t14856 = (t14119 * 7.0_f32);
t14857 = (t14115 * 7.0_f32);
t14858 = (t14855 + origin[0]);
t14859 = (t14856 + t14091);
t14860 = (t14857 + origin[2]);
t14861 = (t14852 + t14858);
t14862 = (t14853 + t14859);
t14863 = (t14854 + t14860);
t14864 = (t14861 - t14849);
t14865 = (t14862 - t14850);
t14866 = (t14863 - t14851);
out.push(Primitive{kind,shape:"box".into(),color:1,points:vec![[t14864, t14865, t14866], [t14846, t14847, t14848], [t14843, t14844, t14845], [t14840, t14841, t14842]]});
t14867 = (axis[0] * 0.2199999988079071_f32);
t14868 = (axis[1] * 0.2199999988079071_f32);
t14869 = (axis[2] * 0.2199999988079071_f32);
t14870 = (t14118 * 0.800000011920929_f32);
t14871 = (t14119 * 0.800000011920929_f32);
t14872 = (t14115 * 0.800000011920929_f32);
t14873 = (t14108 * 0.009999999776482582_f32);
t14874 = (t14109 * 0.009999999776482582_f32);
t14875 = (t14110 * 0.009999999776482582_f32);
t14876 = (axis[0] * 1.0_f32);
t14877 = (axis[1] * 1.0_f32);
t14878 = (axis[2] * 1.0_f32);
t14879 = (t14108 * 1.0299999713897705_f32);
t14880 = (t14109 * 1.0299999713897705_f32);
t14881 = (t14110 * 1.0299999713897705_f32);
t14882 = (t14118 * 7.0_f32);
t14883 = (t14119 * 7.0_f32);
t14884 = (t14115 * 7.0_f32);
t14885 = (t14882 + origin[0]);
t14886 = (t14883 + t14091);
t14887 = (t14884 + origin[2]);
t14888 = (t14879 + t14885);
t14889 = (t14880 + t14886);
t14890 = (t14881 + t14887);
t14891 = (t14876 + t14888);
t14892 = (t14877 + t14889);
t14893 = (t14878 + t14890);
out.push(Primitive{kind,shape:"box".into(),color:1,points:vec![[t14891, t14892, t14893], [t14873, t14874, t14875], [t14870, t14871, t14872], [t14867, t14868, t14869]]});
t14894 = (axis[0] * 0.20000000298023224_f32);
t14895 = (axis[1] * 0.20000000298023224_f32);
t14896 = (axis[2] * 0.20000000298023224_f32);
t14897 = (t14118 * 0.800000011920929_f32);
t14898 = (t14119 * 0.800000011920929_f32);
t14899 = (t14115 * 0.800000011920929_f32);
t14900 = (t14108 * 0.009999999776482582_f32);
t14901 = (t14109 * 0.009999999776482582_f32);
t14902 = (t14110 * 0.009999999776482582_f32);
t14903 = (axis[0] * 2.0_f32);
t14904 = (axis[1] * 2.0_f32);
t14905 = (axis[2] * 2.0_f32);
t14906 = (t14108 * 1.0299999713897705_f32);
t14907 = (t14109 * 1.0299999713897705_f32);
t14908 = (t14110 * 1.0299999713897705_f32);
t14909 = (t14118 * 7.0_f32);
t14910 = (t14119 * 7.0_f32);
t14911 = (t14115 * 7.0_f32);
t14912 = (t14909 + origin[0]);
t14913 = (t14910 + t14091);
t14914 = (t14911 + origin[2]);
t14915 = (t14906 + t14912);
t14916 = (t14907 + t14913);
t14917 = (t14908 + t14914);
t14918 = (t14903 + t14915);
t14919 = (t14904 + t14916);
t14920 = (t14905 + t14917);
out.push(Primitive{kind,shape:"box".into(),color:1,points:vec![[t14918, t14919, t14920], [t14900, t14901, t14902], [t14897, t14898, t14899], [t14894, t14895, t14896]]});
t14921 = (axis[0] * 0.18000000715255737_f32);
t14922 = (axis[1] * 0.18000000715255737_f32);
t14923 = (axis[2] * 0.18000000715255737_f32);
t14924 = (t14118 * 0.800000011920929_f32);
t14925 = (t14119 * 0.800000011920929_f32);
t14926 = (t14115 * 0.800000011920929_f32);
t14927 = (t14108 * 0.009999999776482582_f32);
t14928 = (t14109 * 0.009999999776482582_f32);
t14929 = (t14110 * 0.009999999776482582_f32);
t14930 = (axis[0] * 3.0_f32);
t14931 = (axis[1] * 3.0_f32);
t14932 = (axis[2] * 3.0_f32);
t14933 = (t14108 * 1.0299999713897705_f32);
t14934 = (t14109 * 1.0299999713897705_f32);
t14935 = (t14110 * 1.0299999713897705_f32);
t14936 = (t14118 * 7.0_f32);
t14937 = (t14119 * 7.0_f32);
t14938 = (t14115 * 7.0_f32);
t14939 = (t14936 + origin[0]);
t14940 = (t14937 + t14091);
t14941 = (t14938 + origin[2]);
t14942 = (t14933 + t14939);
t14943 = (t14934 + t14940);
t14944 = (t14935 + t14941);
t14945 = (t14930 + t14942);
t14946 = (t14931 + t14943);
t14947 = (t14932 + t14944);
out.push(Primitive{kind,shape:"box".into(),color:1,points:vec![[t14945, t14946, t14947], [t14927, t14928, t14929], [t14924, t14925, t14926], [t14921, t14922, t14923]]});
t14948 = (axis[0] * 0.1599999964237213_f32);
t14949 = (axis[1] * 0.1599999964237213_f32);
t14950 = (axis[2] * 0.1599999964237213_f32);
t14951 = (t14118 * 0.800000011920929_f32);
t14952 = (t14119 * 0.800000011920929_f32);
t14953 = (t14115 * 0.800000011920929_f32);
t14954 = (t14108 * 0.009999999776482582_f32);
t14955 = (t14109 * 0.009999999776482582_f32);
t14956 = (t14110 * 0.009999999776482582_f32);
t14957 = (axis[0] * 4.0_f32);
t14958 = (axis[1] * 4.0_f32);
t14959 = (axis[2] * 4.0_f32);
t14960 = (t14108 * 1.0299999713897705_f32);
t14961 = (t14109 * 1.0299999713897705_f32);
t14962 = (t14110 * 1.0299999713897705_f32);
t14963 = (t14118 * 7.0_f32);
t14964 = (t14119 * 7.0_f32);
t14965 = (t14115 * 7.0_f32);
t14966 = (t14963 + origin[0]);
t14967 = (t14964 + t14091);
t14968 = (t14965 + origin[2]);
t14969 = (t14960 + t14966);
t14970 = (t14961 + t14967);
t14971 = (t14962 + t14968);
t14972 = (t14957 + t14969);
t14973 = (t14958 + t14970);
t14974 = (t14959 + t14971);
out.push(Primitive{kind,shape:"box".into(),color:1,points:vec![[t14972, t14973, t14974], [t14954, t14955, t14956], [t14951, t14952, t14953], [t14948, t14949, t14950]]});
t14975 = (axis[0] * 0.14000000059604645_f32);
t14976 = (axis[1] * 0.14000000059604645_f32);
t14977 = (axis[2] * 0.14000000059604645_f32);
t14978 = (t14118 * 0.800000011920929_f32);
t14979 = (t14119 * 0.800000011920929_f32);
t14980 = (t14115 * 0.800000011920929_f32);
t14981 = (t14108 * 0.009999999776482582_f32);
t14982 = (t14109 * 0.009999999776482582_f32);
t14983 = (t14110 * 0.009999999776482582_f32);
t14984 = (axis[0] * 5.0_f32);
t14985 = (axis[1] * 5.0_f32);
t14986 = (axis[2] * 5.0_f32);
t14987 = (t14108 * 1.0299999713897705_f32);
t14988 = (t14109 * 1.0299999713897705_f32);
t14989 = (t14110 * 1.0299999713897705_f32);
t14990 = (t14118 * 7.0_f32);
t14991 = (t14119 * 7.0_f32);
t14992 = (t14115 * 7.0_f32);
t14993 = (t14990 + origin[0]);
t14994 = (t14991 + t14091);
t14995 = (t14992 + origin[2]);
t14996 = (t14987 + t14993);
t14997 = (t14988 + t14994);
t14998 = (t14989 + t14995);
t14999 = (t14984 + t14996);
t15000 = (t14985 + t14997);
t15001 = (t14986 + t14998);
out.push(Primitive{kind,shape:"box".into(),color:1,points:vec![[t14999, t15000, t15001], [t14981, t14982, t14983], [t14978, t14979, t14980], [t14975, t14976, t14977]]});
t15002 = (axis[0] * 0.11999999731779099_f32);
t15003 = (axis[1] * 0.11999999731779099_f32);
t15004 = (axis[2] * 0.11999999731779099_f32);
t15005 = (t14118 * 0.800000011920929_f32);
t15006 = (t14119 * 0.800000011920929_f32);
t15007 = (t14115 * 0.800000011920929_f32);
t15008 = (t14108 * 0.009999999776482582_f32);
t15009 = (t14109 * 0.009999999776482582_f32);
t15010 = (t14110 * 0.009999999776482582_f32);
t15011 = (axis[0] * 6.0_f32);
t15012 = (axis[1] * 6.0_f32);
t15013 = (axis[2] * 6.0_f32);
t15014 = (t14108 * 1.0299999713897705_f32);
t15015 = (t14109 * 1.0299999713897705_f32);
t15016 = (t14110 * 1.0299999713897705_f32);
t15017 = (t14118 * 7.0_f32);
t15018 = (t14119 * 7.0_f32);
t15019 = (t14115 * 7.0_f32);
t15020 = (t15017 + origin[0]);
t15021 = (t15018 + t14091);
t15022 = (t15019 + origin[2]);
t15023 = (t15014 + t15020);
t15024 = (t15015 + t15021);
t15025 = (t15016 + t15022);
t15026 = (t15011 + t15023);
t15027 = (t15012 + t15024);
t15028 = (t15013 + t15025);
out.push(Primitive{kind,shape:"box".into(),color:1,points:vec![[t15026, t15027, t15028], [t15008, t15009, t15010], [t15005, t15006, t15007], [t15002, t15003, t15004]]});
t15029 = (axis[0] * 0.10000000149011612_f32);
t15030 = (axis[1] * 0.10000000149011612_f32);
t15031 = (axis[2] * 0.10000000149011612_f32);
t15032 = (t14118 * 0.800000011920929_f32);
t15033 = (t14119 * 0.800000011920929_f32);
t15034 = (t14115 * 0.800000011920929_f32);
t15035 = (t14108 * 0.009999999776482582_f32);
t15036 = (t14109 * 0.009999999776482582_f32);
t15037 = (t14110 * 0.009999999776482582_f32);
t15038 = (axis[0] * 7.0_f32);
t15039 = (axis[1] * 7.0_f32);
t15040 = (axis[2] * 7.0_f32);
t15041 = (t14108 * 1.0299999713897705_f32);
t15042 = (t14109 * 1.0299999713897705_f32);
t15043 = (t14110 * 1.0299999713897705_f32);
t15044 = (t14118 * 7.0_f32);
t15045 = (t14119 * 7.0_f32);
t15046 = (t14115 * 7.0_f32);
t15047 = (t15044 + origin[0]);
t15048 = (t15045 + t14091);
t15049 = (t15046 + origin[2]);
t15050 = (t15041 + t15047);
t15051 = (t15042 + t15048);
t15052 = (t15043 + t15049);
t15053 = (t15038 + t15050);
t15054 = (t15039 + t15051);
t15055 = (t15040 + t15052);
out.push(Primitive{kind,shape:"box".into(),color:1,points:vec![[t15053, t15054, t15055], [t15035, t15036, t15037], [t15032, t15033, t15034], [t15029, t15030, t15031]]});
t15056 = (axis[0] * 8.0_f32);
t15057 = (axis[1] * 8.0_f32);
t15058 = (axis[2] * 8.0_f32);
t15059 = (t14118 * 1.100000023841858_f32);
t15060 = (t14119 * 1.100000023841858_f32);
t15061 = (t14115 * 1.100000023841858_f32);
t15062 = (t14108 * 0.009999999776482582_f32);
t15063 = (t14109 * 0.009999999776482582_f32);
t15064 = (t14110 * 0.009999999776482582_f32);
t15065 = (t14108 * 1.0099999904632568_f32);
t15066 = (t14109 * 1.0099999904632568_f32);
t15067 = (t14110 * 1.0099999904632568_f32);
t15068 = (t14118 * 7.0_f32);
t15069 = (t14119 * 7.0_f32);
t15070 = (t14115 * 7.0_f32);
t15071 = (t15068 + origin[0]);
t15072 = (t15069 + t14091);
t15073 = (t15070 + origin[2]);
t15074 = (t15071 - t15065);
t15075 = (t15072 - t15066);
t15076 = (t15073 - t15067);
out.push(Primitive{kind,shape:"box".into(),color:105,points:vec![[t15074, t15075, t15076], [t15062, t15063, t15064], [t15059, t15060, t15061], [t15056, t15057, t15058]]});
t15077 = (axis[0] * 1.7999999523162842_f32);
t15078 = (axis[1] * 1.7999999523162842_f32);
t15079 = (axis[2] * 1.7999999523162842_f32);
t15080 = (t14118 * 0.4000000059604645_f32);
t15081 = (t14119 * 0.4000000059604645_f32);
t15082 = (t14115 * 0.4000000059604645_f32);
t15083 = (t14108 * 0.009999999776482582_f32);
t15084 = (t14109 * 0.009999999776482582_f32);
t15085 = (t14110 * 0.009999999776482582_f32);
t15086 = (axis[0] * 5.800000190734863_f32);
t15087 = (axis[1] * 5.800000190734863_f32);
t15088 = (axis[2] * 5.800000190734863_f32);
t15089 = (t14108 * 1.0199999809265137_f32);
t15090 = (t14109 * 1.0199999809265137_f32);
t15091 = (t14110 * 1.0199999809265137_f32);
t15092 = (t14118 * 7.25_f32);
t15093 = (t14119 * 7.25_f32);
t15094 = (t14115 * 7.25_f32);
t15095 = (t15092 + origin[0]);
t15096 = (t15093 + t14091);
t15097 = (t15094 + origin[2]);
t15098 = (t15095 - t15089);
t15099 = (t15096 - t15090);
t15100 = (t15097 - t15091);
t15101 = (t15086 + t15098);
t15102 = (t15087 + t15099);
t15103 = (t15088 + t15100);
out.push(Primitive{kind,shape:"box".into(),color:115,points:vec![[t15101, t15102, t15103], [t15083, t15084, t15085], [t15080, t15081, t15082], [t15077, t15078, t15079]]});
t15104 = (axis[0] * 0.30000001192092896_f32);
t15105 = (axis[1] * 0.30000001192092896_f32);
t15106 = (axis[2] * 0.30000001192092896_f32);
t15107 = (t14118 * 0.800000011920929_f32);
t15108 = (t14119 * 0.800000011920929_f32);
t15109 = (t14115 * 0.800000011920929_f32);
t15110 = (t14108 * 0.009999999776482582_f32);
t15111 = (t14109 * 0.009999999776482582_f32);
t15112 = (t14110 * 0.009999999776482582_f32);
t15113 = (axis[0] * 3.0_f32);
t15114 = (axis[1] * 3.0_f32);
t15115 = (axis[2] * 3.0_f32);
t15116 = (t14108 * 1.0299999713897705_f32);
t15117 = (t14109 * 1.0299999713897705_f32);
t15118 = (t14110 * 1.0299999713897705_f32);
t15119 = (t14118 * 7.0_f32);
t15120 = (t14119 * 7.0_f32);
t15121 = (t14115 * 7.0_f32);
t15122 = (t15119 + origin[0]);
t15123 = (t15120 + t14091);
t15124 = (t15121 + origin[2]);
t15125 = (t15122 - t15116);
t15126 = (t15123 - t15117);
t15127 = (t15124 - t15118);
t15128 = (t15113 + t15125);
t15129 = (t15114 + t15126);
t15130 = (t15115 + t15127);
out.push(Primitive{kind,shape:"box".into(),color:1,points:vec![[t15128, t15129, t15130], [t15110, t15111, t15112], [t15107, t15108, t15109], [t15104, t15105, t15106]]});
t15131 = (axis[0] * 0.2800000011920929_f32);
t15132 = (axis[1] * 0.2800000011920929_f32);
t15133 = (axis[2] * 0.2800000011920929_f32);
t15134 = (t14118 * 0.800000011920929_f32);
t15135 = (t14119 * 0.800000011920929_f32);
t15136 = (t14115 * 0.800000011920929_f32);
t15137 = (t14108 * 0.009999999776482582_f32);
t15138 = (t14109 * 0.009999999776482582_f32);
t15139 = (t14110 * 0.009999999776482582_f32);
t15140 = (axis[0] * 2.0_f32);
t15141 = (axis[1] * 2.0_f32);
t15142 = (axis[2] * 2.0_f32);
t15143 = (t14108 * 1.0299999713897705_f32);
t15144 = (t14109 * 1.0299999713897705_f32);
t15145 = (t14110 * 1.0299999713897705_f32);
t15146 = (t14118 * 7.0_f32);
t15147 = (t14119 * 7.0_f32);
t15148 = (t14115 * 7.0_f32);
t15149 = (t15146 + origin[0]);
t15150 = (t15147 + t14091);
t15151 = (t15148 + origin[2]);
t15152 = (t15149 - t15143);
t15153 = (t15150 - t15144);
t15154 = (t15151 - t15145);
t15155 = (t15140 + t15152);
t15156 = (t15141 + t15153);
t15157 = (t15142 + t15154);
out.push(Primitive{kind,shape:"box".into(),color:1,points:vec![[t15155, t15156, t15157], [t15137, t15138, t15139], [t15134, t15135, t15136], [t15131, t15132, t15133]]});
t15158 = (axis[0] * 0.25999999046325684_f32);
t15159 = (axis[1] * 0.25999999046325684_f32);
t15160 = (axis[2] * 0.25999999046325684_f32);
t15161 = (t14118 * 0.800000011920929_f32);
t15162 = (t14119 * 0.800000011920929_f32);
t15163 = (t14115 * 0.800000011920929_f32);
t15164 = (t14108 * 0.009999999776482582_f32);
t15165 = (t14109 * 0.009999999776482582_f32);
t15166 = (t14110 * 0.009999999776482582_f32);
t15167 = (axis[0] * 1.0_f32);
t15168 = (axis[1] * 1.0_f32);
t15169 = (axis[2] * 1.0_f32);
t15170 = (t14108 * 1.0299999713897705_f32);
t15171 = (t14109 * 1.0299999713897705_f32);
t15172 = (t14110 * 1.0299999713897705_f32);
t15173 = (t14118 * 7.0_f32);
t15174 = (t14119 * 7.0_f32);
t15175 = (t14115 * 7.0_f32);
t15176 = (t15173 + origin[0]);
t15177 = (t15174 + t14091);
t15178 = (t15175 + origin[2]);
t15179 = (t15176 - t15170);
t15180 = (t15177 - t15171);
t15181 = (t15178 - t15172);
t15182 = (t15167 + t15179);
t15183 = (t15168 + t15180);
t15184 = (t15169 + t15181);
out.push(Primitive{kind,shape:"box".into(),color:1,points:vec![[t15182, t15183, t15184], [t15164, t15165, t15166], [t15161, t15162, t15163], [t15158, t15159, t15160]]});
t15185 = (axis[0] * 0.23999999463558197_f32);
t15186 = (axis[1] * 0.23999999463558197_f32);
t15187 = (axis[2] * 0.23999999463558197_f32);
t15188 = (t14118 * 0.800000011920929_f32);
t15189 = (t14119 * 0.800000011920929_f32);
t15190 = (t14115 * 0.800000011920929_f32);
t15191 = (t14108 * 0.009999999776482582_f32);
t15192 = (t14109 * 0.009999999776482582_f32);
t15193 = (t14110 * 0.009999999776482582_f32);
t15194 = (axis[0] * 0.0_f32);
t15195 = (axis[1] * 0.0_f32);
t15196 = (axis[2] * 0.0_f32);
t15197 = (t14108 * 1.0299999713897705_f32);
t15198 = (t14109 * 1.0299999713897705_f32);
t15199 = (t14110 * 1.0299999713897705_f32);
t15200 = (t14118 * 7.0_f32);
t15201 = (t14119 * 7.0_f32);
t15202 = (t14115 * 7.0_f32);
t15203 = (t15200 + origin[0]);
t15204 = (t15201 + t14091);
t15205 = (t15202 + origin[2]);
t15206 = (t15203 - t15197);
t15207 = (t15204 - t15198);
t15208 = (t15205 - t15199);
t15209 = (t15194 + t15206);
t15210 = (t15195 + t15207);
t15211 = (t15196 + t15208);
out.push(Primitive{kind,shape:"box".into(),color:1,points:vec![[t15209, t15210, t15211], [t15191, t15192, t15193], [t15188, t15189, t15190], [t15185, t15186, t15187]]});
t15212 = (axis[0] * 0.2199999988079071_f32);
t15213 = (axis[1] * 0.2199999988079071_f32);
t15214 = (axis[2] * 0.2199999988079071_f32);
t15215 = (t14118 * 0.800000011920929_f32);
t15216 = (t14119 * 0.800000011920929_f32);
t15217 = (t14115 * 0.800000011920929_f32);
t15218 = (t14108 * 0.009999999776482582_f32);
t15219 = (t14109 * 0.009999999776482582_f32);
t15220 = (t14110 * 0.009999999776482582_f32);
t15221 = (axis[0] * 1.0_f32);
t15222 = (axis[1] * 1.0_f32);
t15223 = (axis[2] * 1.0_f32);
t15224 = (t14108 * 1.0299999713897705_f32);
t15225 = (t14109 * 1.0299999713897705_f32);
t15226 = (t14110 * 1.0299999713897705_f32);
t15227 = (t14118 * 7.0_f32);
t15228 = (t14119 * 7.0_f32);
t15229 = (t14115 * 7.0_f32);
t15230 = (t15227 + origin[0]);
t15231 = (t15228 + t14091);
t15232 = (t15229 + origin[2]);
t15233 = (t15230 - t15224);
t15234 = (t15231 - t15225);
t15235 = (t15232 - t15226);
t15236 = (t15233 - t15221);
t15237 = (t15234 - t15222);
t15238 = (t15235 - t15223);
out.push(Primitive{kind,shape:"box".into(),color:1,points:vec![[t15236, t15237, t15238], [t15218, t15219, t15220], [t15215, t15216, t15217], [t15212, t15213, t15214]]});
t15239 = (axis[0] * 0.20000000298023224_f32);
t15240 = (axis[1] * 0.20000000298023224_f32);
t15241 = (axis[2] * 0.20000000298023224_f32);
t15242 = (t14118 * 0.800000011920929_f32);
t15243 = (t14119 * 0.800000011920929_f32);
t15244 = (t14115 * 0.800000011920929_f32);
t15245 = (t14108 * 0.009999999776482582_f32);
t15246 = (t14109 * 0.009999999776482582_f32);
t15247 = (t14110 * 0.009999999776482582_f32);
t15248 = (axis[0] * 2.0_f32);
t15249 = (axis[1] * 2.0_f32);
t15250 = (axis[2] * 2.0_f32);
t15251 = (t14108 * 1.0299999713897705_f32);
t15252 = (t14109 * 1.0299999713897705_f32);
t15253 = (t14110 * 1.0299999713897705_f32);
t15254 = (t14118 * 7.0_f32);
t15255 = (t14119 * 7.0_f32);
t15256 = (t14115 * 7.0_f32);
t15257 = (t15254 + origin[0]);
t15258 = (t15255 + t14091);
t15259 = (t15256 + origin[2]);
t15260 = (t15257 - t15251);
t15261 = (t15258 - t15252);
t15262 = (t15259 - t15253);
t15263 = (t15260 - t15248);
t15264 = (t15261 - t15249);
t15265 = (t15262 - t15250);
out.push(Primitive{kind,shape:"box".into(),color:1,points:vec![[t15263, t15264, t15265], [t15245, t15246, t15247], [t15242, t15243, t15244], [t15239, t15240, t15241]]});
t15266 = (axis[0] * 0.18000000715255737_f32);
t15267 = (axis[1] * 0.18000000715255737_f32);
t15268 = (axis[2] * 0.18000000715255737_f32);
t15269 = (t14118 * 0.800000011920929_f32);
t15270 = (t14119 * 0.800000011920929_f32);
t15271 = (t14115 * 0.800000011920929_f32);
t15272 = (t14108 * 0.009999999776482582_f32);
t15273 = (t14109 * 0.009999999776482582_f32);
t15274 = (t14110 * 0.009999999776482582_f32);
t15275 = (axis[0] * 3.0_f32);
t15276 = (axis[1] * 3.0_f32);
t15277 = (axis[2] * 3.0_f32);
t15278 = (t14108 * 1.0299999713897705_f32);
t15279 = (t14109 * 1.0299999713897705_f32);
t15280 = (t14110 * 1.0299999713897705_f32);
t15281 = (t14118 * 7.0_f32);
t15282 = (t14119 * 7.0_f32);
t15283 = (t14115 * 7.0_f32);
t15284 = (t15281 + origin[0]);
t15285 = (t15282 + t14091);
t15286 = (t15283 + origin[2]);
t15287 = (t15284 - t15278);
t15288 = (t15285 - t15279);
t15289 = (t15286 - t15280);
t15290 = (t15287 - t15275);
t15291 = (t15288 - t15276);
t15292 = (t15289 - t15277);
out.push(Primitive{kind,shape:"box".into(),color:1,points:vec![[t15290, t15291, t15292], [t15272, t15273, t15274], [t15269, t15270, t15271], [t15266, t15267, t15268]]});
t15293 = (axis[0] * 0.1599999964237213_f32);
t15294 = (axis[1] * 0.1599999964237213_f32);
t15295 = (axis[2] * 0.1599999964237213_f32);
t15296 = (t14118 * 0.800000011920929_f32);
t15297 = (t14119 * 0.800000011920929_f32);
t15298 = (t14115 * 0.800000011920929_f32);
t15299 = (t14108 * 0.009999999776482582_f32);
t15300 = (t14109 * 0.009999999776482582_f32);
t15301 = (t14110 * 0.009999999776482582_f32);
t15302 = (axis[0] * 4.0_f32);
t15303 = (axis[1] * 4.0_f32);
t15304 = (axis[2] * 4.0_f32);
t15305 = (t14108 * 1.0299999713897705_f32);
t15306 = (t14109 * 1.0299999713897705_f32);
t15307 = (t14110 * 1.0299999713897705_f32);
t15308 = (t14118 * 7.0_f32);
t15309 = (t14119 * 7.0_f32);
t15310 = (t14115 * 7.0_f32);
t15311 = (t15308 + origin[0]);
t15312 = (t15309 + t14091);
t15313 = (t15310 + origin[2]);
t15314 = (t15311 - t15305);
t15315 = (t15312 - t15306);
t15316 = (t15313 - t15307);
t15317 = (t15314 - t15302);
t15318 = (t15315 - t15303);
t15319 = (t15316 - t15304);
out.push(Primitive{kind,shape:"box".into(),color:1,points:vec![[t15317, t15318, t15319], [t15299, t15300, t15301], [t15296, t15297, t15298], [t15293, t15294, t15295]]});
t15320 = (axis[0] * 0.14000000059604645_f32);
t15321 = (axis[1] * 0.14000000059604645_f32);
t15322 = (axis[2] * 0.14000000059604645_f32);
t15323 = (t14118 * 0.800000011920929_f32);
t15324 = (t14119 * 0.800000011920929_f32);
t15325 = (t14115 * 0.800000011920929_f32);
t15326 = (t14108 * 0.009999999776482582_f32);
t15327 = (t14109 * 0.009999999776482582_f32);
t15328 = (t14110 * 0.009999999776482582_f32);
t15329 = (axis[0] * 5.0_f32);
t15330 = (axis[1] * 5.0_f32);
t15331 = (axis[2] * 5.0_f32);
t15332 = (t14108 * 1.0299999713897705_f32);
t15333 = (t14109 * 1.0299999713897705_f32);
t15334 = (t14110 * 1.0299999713897705_f32);
t15335 = (t14118 * 7.0_f32);
t15336 = (t14119 * 7.0_f32);
t15337 = (t14115 * 7.0_f32);
t15338 = (t15335 + origin[0]);
t15339 = (t15336 + t14091);
t15340 = (t15337 + origin[2]);
t15341 = (t15338 - t15332);
t15342 = (t15339 - t15333);
t15343 = (t15340 - t15334);
t15344 = (t15341 - t15329);
t15345 = (t15342 - t15330);
t15346 = (t15343 - t15331);
out.push(Primitive{kind,shape:"box".into(),color:1,points:vec![[t15344, t15345, t15346], [t15326, t15327, t15328], [t15323, t15324, t15325], [t15320, t15321, t15322]]});
t15347 = (axis[0] * 0.11999999731779099_f32);
t15348 = (axis[1] * 0.11999999731779099_f32);
t15349 = (axis[2] * 0.11999999731779099_f32);
t15350 = (t14118 * 0.800000011920929_f32);
t15351 = (t14119 * 0.800000011920929_f32);
t15352 = (t14115 * 0.800000011920929_f32);
t15353 = (t14108 * 0.009999999776482582_f32);
t15354 = (t14109 * 0.009999999776482582_f32);
t15355 = (t14110 * 0.009999999776482582_f32);
t15356 = (axis[0] * 6.0_f32);
t15357 = (axis[1] * 6.0_f32);
t15358 = (axis[2] * 6.0_f32);
t15359 = (t14108 * 1.0299999713897705_f32);
t15360 = (t14109 * 1.0299999713897705_f32);
t15361 = (t14110 * 1.0299999713897705_f32);
t15362 = (t14118 * 7.0_f32);
t15363 = (t14119 * 7.0_f32);
t15364 = (t14115 * 7.0_f32);
t15365 = (t15362 + origin[0]);
t15366 = (t15363 + t14091);
t15367 = (t15364 + origin[2]);
t15368 = (t15365 - t15359);
t15369 = (t15366 - t15360);
t15370 = (t15367 - t15361);
t15371 = (t15368 - t15356);
t15372 = (t15369 - t15357);
t15373 = (t15370 - t15358);
out.push(Primitive{kind,shape:"box".into(),color:1,points:vec![[t15371, t15372, t15373], [t15353, t15354, t15355], [t15350, t15351, t15352], [t15347, t15348, t15349]]});
t15374 = (axis[0] * 0.10000000149011612_f32);
t15375 = (axis[1] * 0.10000000149011612_f32);
t15376 = (axis[2] * 0.10000000149011612_f32);
t15377 = (t14118 * 0.800000011920929_f32);
t15378 = (t14119 * 0.800000011920929_f32);
t15379 = (t14115 * 0.800000011920929_f32);
t15380 = (t14108 * 0.009999999776482582_f32);
t15381 = (t14109 * 0.009999999776482582_f32);
t15382 = (t14110 * 0.009999999776482582_f32);
t15383 = (axis[0] * 7.0_f32);
t15384 = (axis[1] * 7.0_f32);
t15385 = (axis[2] * 7.0_f32);
t15386 = (t14108 * 1.0299999713897705_f32);
t15387 = (t14109 * 1.0299999713897705_f32);
t15388 = (t14110 * 1.0299999713897705_f32);
t15389 = (t14118 * 7.0_f32);
t15390 = (t14119 * 7.0_f32);
t15391 = (t14115 * 7.0_f32);
t15392 = (t15389 + origin[0]);
t15393 = (t15390 + t14091);
t15394 = (t15391 + origin[2]);
t15395 = (t15392 - t15386);
t15396 = (t15393 - t15387);
t15397 = (t15394 - t15388);
t15398 = (t15395 - t15383);
t15399 = (t15396 - t15384);
t15400 = (t15397 - t15385);
out.push(Primitive{kind,shape:"box".into(),color:1,points:vec![[t15398, t15399, t15400], [t15380, t15381, t15382], [t15377, t15378, t15379], [t15374, t15375, t15376]]});
t15401 = (t14418 * 0.0_f32);
t15402 = (t14417 * 0.0_f32);
t15403 = (t15402 + t15401);
t15404 = (t14419 * 0.0_f32);
t15405 = (t15403 + t15404);
t15406 = !((t15405 > 9.999999747378752e-05_f32));
if t15406 {
} else {
}
t15431 = (t14439 * 0.0_f32);
t15432 = (t14438 * 0.0_f32);
t15433 = (t15432 + t15431);
t15434 = (t14440 * 0.0_f32);
t15435 = (t15433 + t15434);
t15436 = !((t15435 > 9.999999747378752e-05_f32));
if t15436 {
} else {
}
t15461 = (t14460 * 0.0_f32);
t15462 = (t14459 * 0.0_f32);
t15463 = (t15462 + t15461);
t15464 = (t14461 * 0.0_f32);
t15465 = (t15463 + t15464);
t15466 = !((t15465 > 9.999999747378752e-05_f32));
if t15466 {
} else {
}
t15491 = (t14475 * 0.0_f32);
t15492 = (t14474 * 0.0_f32);
t15493 = (t15492 + t15491);
t15494 = (t14476 * 0.0_f32);
t15495 = (t15493 + t15494);
t15496 = !((t15495 > 9.999999747378752e-05_f32));
if t15496 {
} else {
}
t15521 = (t14496 * 0.0_f32);
t15522 = (t14495 * 0.0_f32);
t15523 = (t15522 + t15521);
t15524 = (t14497 * 0.0_f32);
t15525 = (t15523 + t15524);
t15526 = !((t15525 > 9.999999747378752e-05_f32));
if t15526 {
} else {
}
t15551 = (t14517 * 0.0_f32);
t15552 = (t14516 * 0.0_f32);
t15553 = (t15552 + t15551);
t15554 = (t14518 * 0.0_f32);
t15555 = (t15553 + t15554);
t15556 = !((t15555 > 9.999999747378752e-05_f32));
if t15556 {
} else {
}
t15581 = (t14538 * 0.0_f32);
t15582 = (t14537 * 0.0_f32);
t15583 = (t15582 + t15581);
t15584 = (t14539 * 0.0_f32);
t15585 = (t15583 + t15584);
t15586 = !((t15585 > 9.999999747378752e-05_f32));
if t15586 {
} else {
}
t15611 = (t14553 * 0.0_f32);
t15612 = (t14552 * 0.0_f32);
t15613 = (t15612 + t15611);
t15614 = (t14554 * 0.0_f32);
t15615 = (t15613 + t15614);
t15616 = !((t15615 > 9.999999747378752e-05_f32));
if t15616 {
} else {
}
t15641 = (t14574 * 0.0_f32);
t15642 = (t14573 * 0.0_f32);
t15643 = (t15642 + t15641);
t15644 = (t14575 * 0.0_f32);
t15645 = (t15643 + t15644);
t15646 = !((t15645 > 9.999999747378752e-05_f32));
if t15646 {
} else {
}
t15671 = (t14595 * 0.0_f32);
t15672 = (t14594 * 0.0_f32);
t15673 = (t15672 + t15671);
t15674 = (t14596 * 0.0_f32);
t15675 = (t15673 + t15674);
t15676 = !((t15675 > 9.999999747378752e-05_f32));
if t15676 {
} else {
}
t15701 = (t14616 * 0.0_f32);
t15702 = (t14615 * 0.0_f32);
t15703 = (t15702 + t15701);
t15704 = (t14617 * 0.0_f32);
t15705 = (t15703 + t15704);
t15706 = !((t15705 > 9.999999747378752e-05_f32));
if t15706 {
} else {
}
t15731 = (t14631 * 0.0_f32);
t15732 = (t14630 * 0.0_f32);
t15733 = (t15732 + t15731);
t15734 = (t14632 * 0.0_f32);
t15735 = (t15733 + t15734);
t15736 = !((t15735 > 9.999999747378752e-05_f32));
if t15736 {
} else {
}
t15761 = (t14652 * 0.0_f32);
t15762 = (t14651 * 0.0_f32);
t15763 = (t15762 + t15761);
t15764 = (t14653 * 0.0_f32);
t15765 = (t15763 + t15764);
t15766 = !((t15765 > 9.999999747378752e-05_f32));
if t15766 {
} else {
}
t15791 = (t14673 * 0.0_f32);
t15792 = (t14672 * 0.0_f32);
t15793 = (t15792 + t15791);
t15794 = (t14674 * 0.0_f32);
t15795 = (t15793 + t15794);
t15796 = !((t15795 > 9.999999747378752e-05_f32));
if t15796 {
} else {
}
t15821 = (t14694 * 0.0_f32);
t15822 = (t14693 * 0.0_f32);
t15823 = (t15822 + t15821);
t15824 = (t14695 * 0.0_f32);
t15825 = (t15823 + t15824);
t15826 = !((t15825 > 9.999999747378752e-05_f32));
if t15826 {
} else {
}
t15851 = (t14709 * 0.0_f32);
t15852 = (t14708 * 0.0_f32);
t15853 = (t15852 + t15851);
t15854 = (t14710 * 0.0_f32);
t15855 = (t15853 + t15854);
t15856 = !((t15855 > 9.999999747378752e-05_f32));
if t15856 {
} else {
}
out.push(Primitive{kind,shape:"triangle".into(),color:184,points:vec![[t14417, t14418, t14419], [t14459, t14460, t14461], [t14438, t14439, t14440]]});
out.push(Primitive{kind,shape:"triangle".into(),color:184,points:vec![[t14417, t14418, t14419], [t14474, t14475, t14476], [t14459, t14460, t14461]]});
out.push(Primitive{kind,shape:"triangle".into(),color:184,points:vec![[t14516, t14517, t14518], [t14537, t14538, t14539], [t14495, t14496, t14497]]});
out.push(Primitive{kind,shape:"triangle".into(),color:184,points:vec![[t14537, t14538, t14539], [t14552, t14553, t14554], [t14495, t14496, t14497]]});
out.push(Primitive{kind,shape:"triangle".into(),color:184,points:vec![[t14417, t14418, t14419], [t14438, t14439, t14440], [t14495, t14496, t14497]]});
out.push(Primitive{kind,shape:"triangle".into(),color:184,points:vec![[t14495, t14496, t14497], [t14438, t14439, t14440], [t14516, t14517, t14518]]});
out.push(Primitive{kind,shape:"triangle".into(),color:184,points:vec![[t14474, t14475, t14476], [t14459, t14460, t14461], [t14495, t14496, t14497]]});
out.push(Primitive{kind,shape:"triangle".into(),color:184,points:vec![[t14495, t14496, t14497], [t14459, t14460, t14461], [t14537, t14538, t14539]]});
out.push(Primitive{kind,shape:"triangle".into(),color:1,points:vec![[t14552, t14553, t14554], [t14474, t14475, t14476], [t14495, t14496, t14497]]});
out.push(Primitive{kind,shape:"triangle".into(),color:1,points:vec![[t14495, t14496, t14497], [t14474, t14475, t14476], [t14417, t14418, t14419]]});
out.push(Primitive{kind,shape:"triangle".into(),color:184,points:vec![[t14630, t14631, t14632], [t14573, t14574, t14575], [t14615, t14616, t14617]]});
out.push(Primitive{kind,shape:"triangle".into(),color:184,points:vec![[t14615, t14616, t14617], [t14573, t14574, t14575], [t14594, t14595, t14596]]});
out.push(Primitive{kind,shape:"triangle".into(),color:184,points:vec![[t14708, t14709, t14710], [t14693, t14694, t14695], [t14651, t14652, t14653]]});
out.push(Primitive{kind,shape:"triangle".into(),color:184,points:vec![[t14651, t14652, t14653], [t14693, t14694, t14695], [t14672, t14673, t14674]]});
out.push(Primitive{kind,shape:"triangle".into(),color:184,points:vec![[t14594, t14595, t14596], [t14573, t14574, t14575], [t14672, t14673, t14674]]});
out.push(Primitive{kind,shape:"triangle".into(),color:184,points:vec![[t14672, t14673, t14674], [t14573, t14574, t14575], [t14651, t14652, t14653]]});
out.push(Primitive{kind,shape:"triangle".into(),color:184,points:vec![[t14615, t14616, t14617], [t14630, t14631, t14632], [t14693, t14694, t14695]]});
out.push(Primitive{kind,shape:"triangle".into(),color:184,points:vec![[t14693, t14694, t14695], [t14630, t14631, t14632], [t14708, t14709, t14710]]});
out.push(Primitive{kind,shape:"triangle".into(),color:1,points:vec![[t14573, t14574, t14575], [t14708, t14709, t14710], [t14651, t14652, t14653]]});
out.push(Primitive{kind,shape:"triangle".into(),color:1,points:vec![[t14630, t14631, t14632], [t14708, t14709, t14710], [t14573, t14574, t14575]]});
}

pub fn kind_32(
    kind: u8,
    terrain: &Terrain,
    origin: V3,
    axis: V3,
    water: f32,
    rng: &mut RandomState,
    out: &mut Vec<Primitive>,
) {
    let mut t15881: f32 = 0.0;
    let mut t15882: f32 = 0.0;
    let mut t15883: f32 = 0.0;
    let mut t15884: f32 = 0.0;
    let mut t15885: f32 = 0.0;
    let mut t15886: f32 = 0.0;
    let mut t15887: f32 = 0.0;
    let mut t15888: f32 = 0.0;
    let mut t15889: f32 = 0.0;
    let mut t15890: f32 = 0.0;
    let mut t15891: f32 = 0.0;
    let mut t15892: f32 = 0.0;
    let mut t15893: f32 = 0.0;
    let mut t15894: f32 = 0.0;
    let mut t15895: f32 = 0.0;
    let mut t15896: f32 = 0.0;
    let mut t15897: f32 = 0.0;
    let mut t15898: f32 = 0.0;
    let mut t15899: f32 = 0.0;
    let mut t15900: f32 = 0.0;
    let mut t15901: f32 = 0.0;
    let mut t15902: f32 = 0.0;
    let mut t15903: f32 = 0.0;
    let mut t15904: f32 = 0.0;
    let mut t15905: f32 = 0.0;
    let mut t15906: f32 = 0.0;
    let mut t15907: f32 = 0.0;
    let mut t15908: f32 = 0.0;
    let mut t15909: f32 = 0.0;
    let mut t15910: f32 = 0.0;
    let mut c15911: u8 = 0;
    let mut t15912: f32 = 0.0;
    let mut t15913: f32 = 0.0;
    let mut t15914: f32 = 0.0;
    let mut t15915: f32 = 0.0;
    let mut t15916: f32 = 0.0;
    let mut t15917: f32 = 0.0;
    let mut t15918: f32 = 0.0;
    let mut t15919: f32 = 0.0;
    let mut t15920: f32 = 0.0;
    let mut t15921: f32 = 0.0;
    let mut t15922: f32 = 0.0;
    let mut t15923: f32 = 0.0;
    let mut c15924: u8 = 0;
    let mut t15925: f32 = 0.0;
    let mut t15926: f32 = 0.0;
    let mut t15927: f32 = 0.0;
    let mut t15928: f32 = 0.0;
    let mut t15929: f32 = 0.0;
    let mut t15930: f32 = 0.0;
    let mut t15931: f32 = 0.0;
    let mut t15932: f32 = 0.0;
    let mut t15933: f32 = 0.0;
    let mut t15934: f32 = 0.0;
    let mut t15935: f32 = 0.0;
    let mut t15936: f32 = 0.0;
    let mut t15937: f32 = 0.0;
    let mut t15938: f32 = 0.0;
    let mut t15939: f32 = 0.0;
    let mut t15940: f32 = 0.0;
    let mut t15941: f32 = 0.0;
    let mut t15942: f32 = 0.0;
    let mut c15943: u8 = 0;
    let mut t15944: f32 = 0.0;
    let mut t15945: f32 = 0.0;
    let mut t15946: f32 = 0.0;
    let mut t15947: f32 = 0.0;
    let mut t15948: f32 = 0.0;
    let mut t15949: f32 = 0.0;
    let mut t15950: f32 = 0.0;
    let mut t15951: f32 = 0.0;
    let mut t15952: f32 = 0.0;
    let mut t15953: f32 = 0.0;
    let mut t15954: f32 = 0.0;
    let mut t15955: f32 = 0.0;
    let mut t15956: f32 = 0.0;
    let mut t15957: f32 = 0.0;
    let mut t15958: f32 = 0.0;
    let mut t15959: f32 = 0.0;
    let mut c15960: u8 = 0;
    let mut t15961: f32 = 0.0;
    let mut t15962: f32 = 0.0;
    let mut t15963: f32 = 0.0;
    let mut t15964: f32 = 0.0;
    let mut t15965: f32 = 0.0;
    let mut t15966: f32 = 0.0;
    let mut t15967: f32 = 0.0;
    let mut t15968: f32 = 0.0;
    let mut t15969: f32 = 0.0;
    let mut t15970: f32 = 0.0;
    let mut t15971: f32 = 0.0;
    let mut t15972: f32 = 0.0;
    let mut t15973: f32 = 0.0;
    let mut t15974: f32 = 0.0;
    let mut t15975: f32 = 0.0;
    let mut t15976: f32 = 0.0;
    let mut t15977: f32 = 0.0;
    t15881 = terrain.height(origin[0], origin[2]);
    t15882 = (axis[0] * 1.0_f32);
    t15883 = (axis[1] * 0.0_f32);
    t15884 = (0.0_f32 * axis[0]);
    t15885 = (0.0_f32 * axis[1]);
    t15886 = (t15883 - t15882);
    t15887 = (axis[2] * 1.0_f32);
    t15888 = (axis[2] * 0.0_f32);
    t15889 = (t15887 - t15885);
    t15890 = (t15884 - t15888);
    t15891 = (t15889 * t15889);
    t15892 = (t15890 * t15890);
    t15893 = (t15892 + t15891);
    t15894 = (t15886 * t15886);
    t15895 = (t15893 + t15894);
    t15896 = sqrt(t15895);
    t15897 = (t15896 + 0.0010000000474974513_f32);
    t15898 = (t15889 / t15897);
    t15899 = (t15890 / t15897);
    t15900 = (t15886 / t15897);
    t15901 = (t15899 * axis[0]);
    t15902 = (t15898 * axis[1]);
    t15903 = (t15898 * axis[2]);
    t15904 = (t15899 * axis[2]);
    t15905 = (t15901 - t15902);
    t15906 = (t15900 * axis[1]);
    t15907 = (t15900 * axis[0]);
    t15908 = (t15906 - t15904);
    t15909 = (t15903 - t15907);
    rng.word();
    t15910 = if rng.word() % 10 <= 2 {
        0.5_f32
    } else {
        0.8_f32
    };
    c15911 = super::PERSON_COLORS[0][(rng.word() % 5) as usize];
    t15912 = (t15910 * 0.30000001192092896_f32);
    t15913 = (t15910 * 0.5_f32);
    t15914 = (axis[0] * t15912);
    t15915 = (axis[1] * t15912);
    t15916 = (axis[2] * t15912);
    t15917 = (t15910 * 0.800000011920929_f32);
    t15918 = (t15908 * t15917);
    t15919 = (t15909 * t15917);
    t15920 = (t15905 * t15917);
    t15921 = (t15898 * t15913);
    t15922 = (t15899 * t15913);
    t15923 = (t15900 * t15913);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: c15911 as u32,
        points: vec![
            [origin[0], t15881, origin[2]],
            [t15921, t15922, t15923],
            [t15918, t15919, t15920],
            [t15914, t15915, t15916],
        ],
    });
    c15924 = super::PERSON_COLORS[1][(rng.word() % 5) as usize];
    t15925 = (t15910 * 0.4000000059604645_f32);
    t15926 = (axis[0] * t15925);
    t15927 = (axis[1] * t15925);
    t15928 = (axis[2] * t15925);
    t15929 = (t15908 * t15913);
    t15930 = (t15909 * t15913);
    t15931 = (t15905 * t15913);
    t15932 = (t15910 * 0.6000000238418579_f32);
    t15933 = (t15898 * t15932);
    t15934 = (t15899 * t15932);
    t15935 = (t15900 * t15932);
    t15936 = (t15910 * 1.149999976158142_f32);
    t15937 = (t15908 * t15936);
    t15938 = (t15909 * t15936);
    t15939 = (t15905 * t15936);
    t15940 = (t15937 + origin[0]);
    t15941 = (t15938 + t15881);
    t15942 = (t15939 + origin[2]);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: c15924 as u32,
        points: vec![
            [t15940, t15941, t15942],
            [t15933, t15934, t15935],
            [t15929, t15930, t15931],
            [t15926, t15927, t15928],
        ],
    });
    c15943 = super::PERSON_COLORS[2][(rng.word() % 5) as usize];
    t15944 = (axis[0] * t15912);
    t15945 = (axis[1] * t15912);
    t15946 = (axis[2] * t15912);
    t15947 = (t15908 * t15912);
    t15948 = (t15909 * t15912);
    t15949 = (t15905 * t15912);
    t15950 = (t15898 * t15912);
    t15951 = (t15899 * t15912);
    t15952 = (t15900 * t15912);
    t15953 = (t15910 * 2.049999952316284_f32);
    t15954 = (t15908 * t15953);
    t15955 = (t15909 * t15953);
    t15956 = (t15905 * t15953);
    t15957 = (t15954 + origin[0]);
    t15958 = (t15955 + t15881);
    t15959 = (t15956 + origin[2]);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: c15943 as u32,
        points: vec![
            [t15957, t15958, t15959],
            [t15950, t15951, t15952],
            [t15947, t15948, t15949],
            [t15944, t15945, t15946],
        ],
    });
    c15960 = super::PERSON_COLORS[3][(rng.word() % 5) as usize];
    t15961 = (axis[0] * t15912);
    t15962 = (axis[1] * t15912);
    t15963 = (axis[2] * t15912);
    t15964 = (t15910 * 0.10000000149011612_f32);
    t15965 = (t15908 * t15964);
    t15966 = (t15909 * t15964);
    t15967 = (t15905 * t15964);
    t15968 = (t15898 * t15912);
    t15969 = (t15899 * t15912);
    t15970 = (t15900 * t15912);
    t15971 = (t15910 * 2.5_f32);
    t15972 = (t15908 * t15971);
    t15973 = (t15909 * t15971);
    t15974 = (t15905 * t15971);
    t15975 = (t15972 + origin[0]);
    t15976 = (t15973 + t15881);
    t15977 = (t15974 + origin[2]);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: c15960 as u32,
        points: vec![
            [t15975, t15976, t15977],
            [t15968, t15969, t15970],
            [t15965, t15966, t15967],
            [t15961, t15962, t15963],
        ],
    });
}

pub fn kind_34(
    kind: u8,
    terrain: &Terrain,
    origin: V3,
    axis: V3,
    water: f32,
    rng: &mut RandomState,
    out: &mut Vec<Primitive>,
) {
    let mut t15978: f32 = 0.0;
    let mut t15980: f32 = 0.0;
    let mut t15981: f32 = 0.0;
    let mut t15983: f32 = 0.0;
    let mut t15984: f32 = 0.0;
    let mut t15986: f32 = 0.0;
    let mut t15987: f32 = 0.0;
    let mut t15989: f32 = 0.0;
    let mut t15990: f32 = 0.0;
    let mut t15991: f32 = 0.0;
    let mut t15992: f32 = 0.0;
    let mut t15993: f32 = 0.0;
    let mut t15994: f32 = 0.0;
    let mut t15995: f32 = 0.0;
    let mut t15996: f32 = 0.0;
    let mut t15997: f32 = 0.0;
    let mut t15998: f32 = 0.0;
    let mut t15999: f32 = 0.0;
    let mut t16000: f32 = 0.0;
    let mut t16001: f32 = 0.0;
    let mut t16002: f32 = 0.0;
    let mut t16003: f32 = 0.0;
    let mut t16004: f32 = 0.0;
    let mut t16005: f32 = 0.0;
    let mut t16006: f32 = 0.0;
    let mut t16007: f32 = 0.0;
    let mut t16008: f32 = 0.0;
    let mut t16009: f32 = 0.0;
    let mut t16010: f32 = 0.0;
    let mut t16011: f32 = 0.0;
    let mut t16012: f32 = 0.0;
    let mut t16013: f32 = 0.0;
    let mut t16014: f32 = 0.0;
    let mut t16015: f32 = 0.0;
    let mut t16016: f32 = 0.0;
    let mut t16017: f32 = 0.0;
    let mut t16018: f32 = 0.0;
    let mut t16019: f32 = 0.0;
    let mut t16020: f32 = 0.0;
    let mut t16021: f32 = 0.0;
    let mut t16022: f32 = 0.0;
    let mut t16023: f32 = 0.0;
    let mut t16024: f32 = 0.0;
    let mut t16025: f32 = 0.0;
    let mut t16026: f32 = 0.0;
    let mut t16027: f32 = 0.0;
    let mut t16028: f32 = 0.0;
    let mut t16029: f32 = 0.0;
    let mut t16030: f32 = 0.0;
    let mut t16031: f32 = 0.0;
    let mut t16032: f32 = 0.0;
    let mut t16033: f32 = 0.0;
    let mut t16034: f32 = 0.0;
    let mut t16035: f32 = 0.0;
    let mut t16036: f32 = 0.0;
    let mut t16037: f32 = 0.0;
    let mut t16038: f32 = 0.0;
    let mut t16039: f32 = 0.0;
    let mut t16040: f32 = 0.0;
    let mut t16041: f32 = 0.0;
    let mut t16042: f32 = 0.0;
    let mut t16043: f32 = 0.0;
    let mut t16044: f32 = 0.0;
    let mut t16045: f32 = 0.0;
    let mut t16046: f32 = 0.0;
    let mut t16047: f32 = 0.0;
    let mut t16048: f32 = 0.0;
    let mut t16049: f32 = 0.0;
    let mut t16050: f32 = 0.0;
    let mut t16052: f32 = 0.0;
    let mut t16053: f32 = 0.0;
    let mut t16055: f32 = 0.0;
    let mut t16056: f32 = 0.0;
    let mut t16058: f32 = 0.0;
    let mut t16059: f32 = 0.0;
    let mut t16061: f32 = 0.0;
    let mut t16062: f32 = 0.0;
    let mut t16064: f32 = 0.0;
    let mut t16065: f32 = 0.0;
    let mut t16067: f32 = 0.0;
    let mut t16068: f32 = 0.0;
    let mut t16070: f32 = 0.0;
    let mut t16071: f32 = 0.0;
    let mut t16073: f32 = 0.0;
    let mut t16074: f32 = 0.0;
    let mut t16076: f32 = 0.0;
    let mut t16077: f32 = 0.0;
    let mut t16079: f32 = 0.0;
    let mut t16080: f32 = 0.0;
    let mut t16082: f32 = 0.0;
    let mut t16083: f32 = 0.0;
    let mut t16085: f32 = 0.0;
    let mut t16086: f32 = 0.0;
    let mut t16088: f32 = 0.0;
    let mut t16089: f32 = 0.0;
    let mut t16091: f32 = 0.0;
    let mut t16092: f32 = 0.0;
    let mut t16094: f32 = 0.0;
    let mut t16095: f32 = 0.0;
    let mut t16097: f32 = 0.0;
    let mut t16098: f32 = 0.0;
    let mut t16099: f32 = 0.0;
    let mut t16100: f32 = 0.0;
    let mut t16101: f32 = 0.0;
    let mut t16102: f32 = 0.0;
    let mut t16103: f32 = 0.0;
    let mut t16104: f32 = 0.0;
    let mut t16105: f32 = 0.0;
    let mut t16106: f32 = 0.0;
    let mut t16107: bool = false;
    let mut t16132: f32 = 0.0;
    let mut t16133: f32 = 0.0;
    let mut t16134: f32 = 0.0;
    let mut t16135: f32 = 0.0;
    let mut t16136: f32 = 0.0;
    let mut t16137: f32 = 0.0;
    let mut t16138: f32 = 0.0;
    let mut t16139: f32 = 0.0;
    let mut t16140: f32 = 0.0;
    let mut t16141: bool = false;
    let mut t16166: f32 = 0.0;
    let mut t16167: f32 = 0.0;
    let mut t16168: f32 = 0.0;
    let mut t16169: f32 = 0.0;
    let mut t16170: f32 = 0.0;
    let mut t16171: f32 = 0.0;
    let mut t16172: f32 = 0.0;
    let mut t16173: f32 = 0.0;
    let mut t16174: f32 = 0.0;
    let mut t16175: bool = false;
    let mut t16200: f32 = 0.0;
    let mut t16201: f32 = 0.0;
    let mut t16202: f32 = 0.0;
    let mut t16203: f32 = 0.0;
    let mut t16204: f32 = 0.0;
    let mut t16205: f32 = 0.0;
    let mut t16206: f32 = 0.0;
    let mut t16207: f32 = 0.0;
    let mut t16208: f32 = 0.0;
    let mut t16209: bool = false;
    t15978 = (axis[0] * 2.0_f32);
    t15980 = (axis[2] * 2.0_f32);
    t15981 = (t15978 + origin[0]);
    t15983 = (t15980 + origin[2]);
    t15984 = (axis[0] * 2.0_f32);
    t15986 = (axis[2] * 2.0_f32);
    t15987 = (origin[0] - t15984);
    t15989 = (origin[2] - t15986);
    t15990 = terrain.height(t15981, t15983);
    t15991 = terrain.height(t15987, t15989);
    t15992 = (t15990 - t15991);
    t15993 = (t15992 / 2.0_f32);
    t15994 = (t15993 * 0.5_f32);
    t15995 = (axis[0] * axis[0]);
    t15996 = (t15994 * t15994);
    t15997 = (axis[2] * axis[2]);
    t15998 = (t15995 + t15996);
    t15999 = (t15998 + t15997);
    t16000 = sqrt(t15999);
    t16001 = (t16000 + 0.0010000000474974513_f32);
    t16002 = (axis[0] / t16001);
    t16003 = (t15994 / t16001);
    t16004 = (axis[2] / t16001);
    t16005 = (t15991 + t15990);
    t16006 = (t16005 * 0.5_f32);
    t16007 = (t16003 * 0.0_f32);
    t16008 = (t16002 * 1.0_f32);
    t16009 = (t16007 - t16008);
    t16010 = (0.0_f32 * t16002);
    t16011 = (t16004 * 0.0_f32);
    t16012 = (t16004 * 1.0_f32);
    t16013 = (0.0_f32 * t16003);
    t16014 = (t16010 - t16011);
    t16015 = (t16012 - t16013);
    t16016 = (t16015 * t16015);
    t16017 = (t16014 * t16014);
    t16018 = (t16017 + t16016);
    t16019 = (t16009 * t16009);
    t16020 = (t16018 + t16019);
    t16021 = sqrt(t16020);
    t16022 = (t16021 + 0.0010000000474974513_f32);
    t16023 = (t16015 / t16022);
    t16024 = (t16014 / t16022);
    t16025 = (t16009 / t16022);
    t16026 = (t16023 * t16003);
    t16027 = (t16024 * t16002);
    t16028 = (t16023 * t16004);
    t16029 = (t16024 * t16004);
    t16030 = (t16027 - t16026);
    t16031 = (t16025 * t16003);
    t16032 = (t16025 * t16002);
    t16033 = (t16031 - t16029);
    t16034 = (t16028 - t16032);
    t16035 = (t16002 * 2.0_f32);
    t16036 = (t16003 * 2.0_f32);
    t16037 = (t16004 * 2.0_f32);
    t16038 = (t16033 * 0.8999999761581421_f32);
    t16039 = (t16034 * 0.8999999761581421_f32);
    t16040 = (t16030 * 0.8999999761581421_f32);
    t16041 = (t16023 * 0.5_f32);
    t16042 = (t16024 * 0.5_f32);
    t16043 = (t16025 * 0.5_f32);
    t16044 = (t16033 * 0.8999999761581421_f32);
    t16045 = (t16034 * 0.8999999761581421_f32);
    t16046 = (t16030 * 0.8999999761581421_f32);
    t16047 = (t16044 + origin[0]);
    t16048 = (t16045 + t16006);
    t16049 = (t16046 + origin[2]);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 156,
        points: vec![
            [t16047, t16048, t16049],
            [t16041, t16042, t16043],
            [t16038, t16039, t16040],
            [t16035, t16036, t16037],
        ],
    });
    t16050 = (t16002 * 2.0_f32);
    t16052 = (t16004 * 2.0_f32);
    t16053 = (t16023 * 0.800000011920929_f32);
    t16055 = (t16025 * 0.800000011920929_f32);
    t16056 = (t16053 + origin[0]);
    t16058 = (t16055 + origin[2]);
    t16059 = (t16050 + t16056);
    t16061 = (t16052 + t16058);
    t16062 = (t16002 * 2.0_f32);
    t16064 = (t16004 * 2.0_f32);
    t16065 = (t16023 * 0.800000011920929_f32);
    t16067 = (t16025 * 0.800000011920929_f32);
    t16068 = (origin[0] - t16065);
    t16070 = (origin[2] - t16067);
    t16071 = (t16062 + t16068);
    t16073 = (t16064 + t16070);
    t16074 = (t16002 * 2.0_f32);
    t16076 = (t16004 * 2.0_f32);
    t16077 = (t16023 * 0.800000011920929_f32);
    t16079 = (t16025 * 0.800000011920929_f32);
    t16080 = (t16077 + origin[0]);
    t16082 = (t16079 + origin[2]);
    t16083 = (t16074 + t16080);
    t16085 = (t16076 + t16082);
    t16086 = (t16002 * 2.0_f32);
    t16088 = (t16004 * 2.0_f32);
    t16089 = (t16023 * 0.800000011920929_f32);
    t16091 = (t16025 * 0.800000011920929_f32);
    t16092 = (origin[0] - t16089);
    t16094 = (origin[2] - t16091);
    t16095 = (t16086 + t16092);
    t16097 = (t16088 + t16094);
    t16098 = terrain.height(t16059, t16061);
    t16099 = (t16059 - 0.0_f32);
    t16100 = (t16098 - 0.0_f32);
    t16101 = (t16061 - 0.0_f32);
    t16102 = (t16100 * 0.0_f32);
    t16103 = (t16099 * 0.0_f32);
    t16104 = (t16102 + t16103);
    t16105 = (t16101 * 0.0_f32);
    t16106 = (t16104 + t16105);
    t16107 = !(t16106 > 9.999999747378752e-05_f32);
    if t16107 {
    } else {
    }
    t16132 = terrain.height(t16071, t16073);
    t16133 = (t16071 - 0.0_f32);
    t16134 = (t16132 - 0.0_f32);
    t16135 = (t16073 - 0.0_f32);
    t16136 = (t16134 * 0.0_f32);
    t16137 = (t16133 * 0.0_f32);
    t16138 = (t16136 + t16137);
    t16139 = (t16135 * 0.0_f32);
    t16140 = (t16138 + t16139);
    t16141 = !(t16140 > 9.999999747378752e-05_f32);
    if t16141 {
    } else {
    }
    t16166 = terrain.height(t16083, t16085);
    t16167 = (t16083 - 0.0_f32);
    t16168 = (t16166 - 0.0_f32);
    t16169 = (t16085 - 0.0_f32);
    t16170 = (t16168 * 0.0_f32);
    t16171 = (t16167 * 0.0_f32);
    t16172 = (t16170 + t16171);
    t16173 = (t16169 * 0.0_f32);
    t16174 = (t16172 + t16173);
    t16175 = !(t16174 > 9.999999747378752e-05_f32);
    if t16175 {
    } else {
    }
    t16200 = terrain.height(t16095, t16097);
    t16201 = (t16095 - 0.0_f32);
    t16202 = (t16200 - 0.0_f32);
    t16203 = (t16097 - 0.0_f32);
    t16204 = (t16202 * 0.0_f32);
    t16205 = (t16201 * 0.0_f32);
    t16206 = (t16204 + t16205);
    t16207 = (t16203 * 0.0_f32);
    t16208 = (t16206 + t16207);
    t16209 = !(t16208 > 9.999999747378752e-05_f32);
    if t16209 {
    } else {
    }
}

pub fn kind_35(
    kind: u8,
    terrain: &Terrain,
    origin: V3,
    axis: V3,
    water: f32,
    rng: &mut RandomState,
    out: &mut Vec<Primitive>,
) {
    let mut t16234: f32 = 0.0;
    let mut t16236: f32 = 0.0;
    let mut t16237: f32 = 0.0;
    let mut t16239: f32 = 0.0;
    let mut t16240: f32 = 0.0;
    let mut t16242: f32 = 0.0;
    let mut t16243: f32 = 0.0;
    let mut t16245: f32 = 0.0;
    let mut t16246: f32 = 0.0;
    let mut t16247: f32 = 0.0;
    let mut t16248: f32 = 0.0;
    let mut t16249: f32 = 0.0;
    let mut t16250: f32 = 0.0;
    let mut t16251: f32 = 0.0;
    let mut t16252: f32 = 0.0;
    let mut t16253: f32 = 0.0;
    let mut t16254: f32 = 0.0;
    let mut t16255: f32 = 0.0;
    let mut t16256: f32 = 0.0;
    let mut t16257: f32 = 0.0;
    let mut t16258: f32 = 0.0;
    let mut t16259: f32 = 0.0;
    let mut t16260: f32 = 0.0;
    let mut t16261: f32 = 0.0;
    let mut t16262: f32 = 0.0;
    let mut t16263: f32 = 0.0;
    let mut t16264: f32 = 0.0;
    let mut t16265: f32 = 0.0;
    let mut t16266: f32 = 0.0;
    let mut t16267: f32 = 0.0;
    let mut t16268: f32 = 0.0;
    let mut t16269: f32 = 0.0;
    let mut t16270: f32 = 0.0;
    let mut t16271: f32 = 0.0;
    let mut t16272: f32 = 0.0;
    let mut t16273: f32 = 0.0;
    let mut t16274: f32 = 0.0;
    let mut t16275: f32 = 0.0;
    let mut t16276: f32 = 0.0;
    let mut t16277: f32 = 0.0;
    let mut t16278: f32 = 0.0;
    let mut t16279: f32 = 0.0;
    let mut t16280: f32 = 0.0;
    let mut t16281: f32 = 0.0;
    let mut t16282: f32 = 0.0;
    let mut t16283: f32 = 0.0;
    let mut t16284: f32 = 0.0;
    let mut t16285: f32 = 0.0;
    let mut t16286: f32 = 0.0;
    let mut t16287: f32 = 0.0;
    let mut t16288: f32 = 0.0;
    let mut t16289: f32 = 0.0;
    let mut t16290: f32 = 0.0;
    let mut t16291: f32 = 0.0;
    let mut t16292: f32 = 0.0;
    let mut t16293: f32 = 0.0;
    let mut t16294: f32 = 0.0;
    let mut t16295: f32 = 0.0;
    let mut t16296: f32 = 0.0;
    let mut t16297: f32 = 0.0;
    let mut t16298: f32 = 0.0;
    let mut t16299: f32 = 0.0;
    let mut t16300: f32 = 0.0;
    let mut t16301: f32 = 0.0;
    let mut t16302: f32 = 0.0;
    let mut t16303: f32 = 0.0;
    let mut t16304: f32 = 0.0;
    let mut t16305: f32 = 0.0;
    let mut t16306: f32 = 0.0;
    let mut t16308: f32 = 0.0;
    let mut t16309: f32 = 0.0;
    let mut t16311: f32 = 0.0;
    let mut t16312: f32 = 0.0;
    let mut t16314: f32 = 0.0;
    let mut t16315: f32 = 0.0;
    let mut t16317: f32 = 0.0;
    let mut t16318: f32 = 0.0;
    let mut t16320: f32 = 0.0;
    let mut t16321: f32 = 0.0;
    let mut t16323: f32 = 0.0;
    let mut t16324: f32 = 0.0;
    let mut t16326: f32 = 0.0;
    let mut t16327: f32 = 0.0;
    let mut t16329: f32 = 0.0;
    let mut t16330: f32 = 0.0;
    let mut t16332: f32 = 0.0;
    let mut t16333: f32 = 0.0;
    let mut t16335: f32 = 0.0;
    let mut t16336: f32 = 0.0;
    let mut t16338: f32 = 0.0;
    let mut t16339: f32 = 0.0;
    let mut t16341: f32 = 0.0;
    let mut t16342: f32 = 0.0;
    let mut t16344: f32 = 0.0;
    let mut t16345: f32 = 0.0;
    let mut t16347: f32 = 0.0;
    let mut t16348: f32 = 0.0;
    let mut t16350: f32 = 0.0;
    let mut t16351: f32 = 0.0;
    let mut t16353: f32 = 0.0;
    let mut t16354: f32 = 0.0;
    let mut t16355: f32 = 0.0;
    let mut t16356: f32 = 0.0;
    let mut t16357: f32 = 0.0;
    let mut t16358: f32 = 0.0;
    let mut t16359: f32 = 0.0;
    let mut t16360: f32 = 0.0;
    let mut t16361: f32 = 0.0;
    let mut t16362: f32 = 0.0;
    let mut t16363: bool = false;
    let mut t16388: f32 = 0.0;
    let mut t16389: f32 = 0.0;
    let mut t16390: f32 = 0.0;
    let mut t16391: f32 = 0.0;
    let mut t16392: f32 = 0.0;
    let mut t16393: f32 = 0.0;
    let mut t16394: f32 = 0.0;
    let mut t16395: f32 = 0.0;
    let mut t16396: f32 = 0.0;
    let mut t16397: bool = false;
    let mut t16422: f32 = 0.0;
    let mut t16423: f32 = 0.0;
    let mut t16424: f32 = 0.0;
    let mut t16425: f32 = 0.0;
    let mut t16426: f32 = 0.0;
    let mut t16427: f32 = 0.0;
    let mut t16428: f32 = 0.0;
    let mut t16429: f32 = 0.0;
    let mut t16430: f32 = 0.0;
    let mut t16431: bool = false;
    let mut t16456: f32 = 0.0;
    let mut t16457: f32 = 0.0;
    let mut t16458: f32 = 0.0;
    let mut t16459: f32 = 0.0;
    let mut t16460: f32 = 0.0;
    let mut t16461: f32 = 0.0;
    let mut t16462: f32 = 0.0;
    let mut t16463: f32 = 0.0;
    let mut t16464: f32 = 0.0;
    let mut t16465: bool = false;
    t16234 = (axis[0] * 1.0_f32);
    t16236 = (axis[2] * 1.0_f32);
    t16237 = (t16234 + origin[0]);
    t16239 = (t16236 + origin[2]);
    t16240 = (axis[0] * 1.0_f32);
    t16242 = (axis[2] * 1.0_f32);
    t16243 = (origin[0] - t16240);
    t16245 = (origin[2] - t16242);
    t16246 = terrain.height(t16237, t16239);
    t16247 = terrain.height(t16243, t16245);
    t16248 = (t16246 - t16247);
    t16249 = (t16248 / 1.0_f32);
    t16250 = (t16249 * 0.5_f32);
    t16251 = (axis[0] * axis[0]);
    t16252 = (t16250 * t16250);
    t16253 = (axis[2] * axis[2]);
    t16254 = (t16251 + t16252);
    t16255 = (t16254 + t16253);
    t16256 = sqrt(t16255);
    t16257 = (t16256 + 0.0010000000474974513_f32);
    t16258 = (axis[0] / t16257);
    t16259 = (t16250 / t16257);
    t16260 = (axis[2] / t16257);
    t16261 = (t16247 + t16246);
    t16262 = (t16261 * 0.5_f32);
    t16263 = (t16259 * 0.0_f32);
    t16264 = (t16258 * 1.0_f32);
    t16265 = (t16263 - t16264);
    t16266 = (0.0_f32 * t16258);
    t16267 = (t16260 * 0.0_f32);
    t16268 = (t16260 * 1.0_f32);
    t16269 = (0.0_f32 * t16259);
    t16270 = (t16266 - t16267);
    t16271 = (t16268 - t16269);
    t16272 = (t16271 * t16271);
    t16273 = (t16270 * t16270);
    t16274 = (t16273 + t16272);
    t16275 = (t16265 * t16265);
    t16276 = (t16274 + t16275);
    t16277 = sqrt(t16276);
    t16278 = (t16277 + 0.0010000000474974513_f32);
    t16279 = (t16271 / t16278);
    t16280 = (t16270 / t16278);
    t16281 = (t16265 / t16278);
    t16282 = (t16279 * t16259);
    t16283 = (t16280 * t16258);
    t16284 = (t16279 * t16260);
    t16285 = (t16280 * t16260);
    t16286 = (t16283 - t16282);
    t16287 = (t16281 * t16259);
    t16288 = (t16281 * t16258);
    t16289 = (t16287 - t16285);
    t16290 = (t16284 - t16288);
    t16291 = (t16258 * 1.0_f32);
    t16292 = (t16259 * 1.0_f32);
    t16293 = (t16260 * 1.0_f32);
    t16294 = (t16289 * 0.8999999761581421_f32);
    t16295 = (t16290 * 0.8999999761581421_f32);
    t16296 = (t16286 * 0.8999999761581421_f32);
    t16297 = (t16279 * 0.5_f32);
    t16298 = (t16280 * 0.5_f32);
    t16299 = (t16281 * 0.5_f32);
    t16300 = (t16289 * 0.8999999761581421_f32);
    t16301 = (t16290 * 0.8999999761581421_f32);
    t16302 = (t16286 * 0.8999999761581421_f32);
    t16303 = (t16300 + origin[0]);
    t16304 = (t16301 + t16262);
    t16305 = (t16302 + origin[2]);
    out.push(Primitive {
        kind,
        shape: "box".into(),
        color: 156,
        points: vec![
            [t16303, t16304, t16305],
            [t16297, t16298, t16299],
            [t16294, t16295, t16296],
            [t16291, t16292, t16293],
        ],
    });
    t16306 = (t16258 * 1.0_f32);
    t16308 = (t16260 * 1.0_f32);
    t16309 = (t16279 * 0.800000011920929_f32);
    t16311 = (t16281 * 0.800000011920929_f32);
    t16312 = (t16309 + origin[0]);
    t16314 = (t16311 + origin[2]);
    t16315 = (t16306 + t16312);
    t16317 = (t16308 + t16314);
    t16318 = (t16258 * 1.0_f32);
    t16320 = (t16260 * 1.0_f32);
    t16321 = (t16279 * 0.800000011920929_f32);
    t16323 = (t16281 * 0.800000011920929_f32);
    t16324 = (origin[0] - t16321);
    t16326 = (origin[2] - t16323);
    t16327 = (t16318 + t16324);
    t16329 = (t16320 + t16326);
    t16330 = (t16258 * 1.0_f32);
    t16332 = (t16260 * 1.0_f32);
    t16333 = (t16279 * 0.800000011920929_f32);
    t16335 = (t16281 * 0.800000011920929_f32);
    t16336 = (t16333 + origin[0]);
    t16338 = (t16335 + origin[2]);
    t16339 = (t16330 + t16336);
    t16341 = (t16332 + t16338);
    t16342 = (t16258 * 1.0_f32);
    t16344 = (t16260 * 1.0_f32);
    t16345 = (t16279 * 0.800000011920929_f32);
    t16347 = (t16281 * 0.800000011920929_f32);
    t16348 = (origin[0] - t16345);
    t16350 = (origin[2] - t16347);
    t16351 = (t16342 + t16348);
    t16353 = (t16344 + t16350);
    t16354 = terrain.height(t16315, t16317);
    t16355 = (t16315 - 0.0_f32);
    t16356 = (t16354 - 0.0_f32);
    t16357 = (t16317 - 0.0_f32);
    t16358 = (t16356 * 0.0_f32);
    t16359 = (t16355 * 0.0_f32);
    t16360 = (t16358 + t16359);
    t16361 = (t16357 * 0.0_f32);
    t16362 = (t16360 + t16361);
    t16363 = !(t16362 > 9.999999747378752e-05_f32);
    if t16363 {
    } else {
    }
    t16388 = terrain.height(t16327, t16329);
    t16389 = (t16327 - 0.0_f32);
    t16390 = (t16388 - 0.0_f32);
    t16391 = (t16329 - 0.0_f32);
    t16392 = (t16390 * 0.0_f32);
    t16393 = (t16389 * 0.0_f32);
    t16394 = (t16392 + t16393);
    t16395 = (t16391 * 0.0_f32);
    t16396 = (t16394 + t16395);
    t16397 = !(t16396 > 9.999999747378752e-05_f32);
    if t16397 {
    } else {
    }
    t16422 = terrain.height(t16339, t16341);
    t16423 = (t16339 - 0.0_f32);
    t16424 = (t16422 - 0.0_f32);
    t16425 = (t16341 - 0.0_f32);
    t16426 = (t16424 * 0.0_f32);
    t16427 = (t16423 * 0.0_f32);
    t16428 = (t16426 + t16427);
    t16429 = (t16425 * 0.0_f32);
    t16430 = (t16428 + t16429);
    t16431 = !(t16430 > 9.999999747378752e-05_f32);
    if t16431 {
    } else {
    }
    t16456 = terrain.height(t16351, t16353);
    t16457 = (t16351 - 0.0_f32);
    t16458 = (t16456 - 0.0_f32);
    t16459 = (t16353 - 0.0_f32);
    t16460 = (t16458 * 0.0_f32);
    t16461 = (t16457 * 0.0_f32);
    t16462 = (t16460 + t16461);
    t16463 = (t16459 * 0.0_f32);
    t16464 = (t16462 + t16463);
    t16465 = !(t16464 > 9.999999747378752e-05_f32);
    if t16465 {
    } else {
    }
}

pub fn dispatch(
    kind: u8,
    t: &Terrain,
    p: V3,
    a: V3,
    rng: &mut RandomState,
    out: &mut Vec<Primitive>,
) -> bool {
    match kind {
        1 => kind_1(kind, t, p, a, t.water_level, rng, out),

        2 => kind_2(kind, t, p, a, t.water_level, rng, out),

        3 => kind_3(kind, t, p, a, t.water_level, rng, out),

        4 => kind_4(kind, t, p, a, t.water_level, rng, out),

        5 => kind_5(kind, t, p, a, t.water_level, rng, out),

        6 => kind_6(kind, t, p, a, t.water_level, rng, out),

        7 => kind_7(kind, t, p, a, t.water_level, rng, out),

        8 => kind_8(kind, t, p, a, t.water_level, rng, out),

        9 => kind_9(kind, t, p, a, t.water_level, rng, out),

        10 => kind_10(kind, t, p, a, t.water_level, rng, out),

        11 => kind_11(kind, t, p, a, t.water_level, rng, out),

        12 => kind_12(kind, t, p, a, t.water_level, rng, out),

        13 => kind_13(kind, t, p, a, t.water_level, rng, out),

        14 => kind_14(kind, t, p, a, t.water_level, rng, out),

        15 => kind_15(kind, t, p, a, t.water_level, rng, out),

        16 => kind_16(kind, t, p, a, t.water_level, rng, out),

        17 => kind_17(kind, t, p, a, t.water_level, rng, out),

        18 => kind_18(kind, t, p, a, t.water_level, rng, out),

        19 => kind_19(kind, t, p, a, t.water_level, rng, out),

        20 => kind_20(kind, t, p, a, t.water_level, rng, out),

        21 => kind_21(kind, t, p, a, t.water_level, rng, out),

        22 => kind_22(kind, t, p, a, t.water_level, rng, out),

        23 => kind_23(kind, t, p, a, t.water_level, rng, out),

        24 => kind_24(kind, t, p, a, t.water_level, rng, out),

        25 => kind_25(kind, t, p, a, t.water_level, rng, out),

        26 => kind_26(kind, t, p, a, t.water_level, rng, out),

        27 => kind_27(kind, t, p, a, t.water_level, rng, out),

        28 => kind_28(kind, t, p, a, t.water_level, rng, out),

        29 => kind_29(kind, t, p, a, t.water_level, rng, out),

        30 => kind_30(kind, t, p, a, t.water_level, rng, out),

        32 => kind_32(kind, t, p, a, t.water_level, rng, out),

        34 => kind_34(kind, t, p, a, t.water_level, rng, out),

        35 => kind_35(kind, t, p, a, t.water_level, rng, out),

        36 => kind_25(kind, t, p, a, t.water_level, rng, out),

        _ => return false,
    }
    true
}
