#![allow(unused_assignments, unused_variables, unused_parens, clippy::all)]
use super::collision::{Response, geometry_contact};
use super::{math::*, records::Vehicle, world::World};
fn kind_1(v: &mut Vehicle, w: &mut World, origin: V3, axis: V3, scratch: &mut V3) {
    let mut t1: f32 = 0.0;
    let mut t2: f32 = 0.0;
    let mut t3: f32 = 0.0;
    let mut t7: f32 = 0.0;
    let mut t8: f32 = 0.0;
    let mut t9: f32 = 0.0;
    let mut t10: f32 = 0.0;
    let mut t11: f32 = 0.0;
    let mut t12: f32 = 0.0;
    let mut t13: bool = false;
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
    let mut t49: bool = false;
    let mut t58: bool = false;
    let mut t70: f32 = 0.0;
    let mut t71: f32 = 0.0;
    let mut t72: f32 = 0.0;
    let mut t73: f32 = 0.0;
    let mut t74: f32 = 0.0;
    let mut t75: f32 = 0.0;
    let mut t76: f32 = 0.0;
    let mut t77: f32 = 0.0;
    let mut t78: f32 = 0.0;
    let mut t79: f32 = 0.0;
    let mut t80: f32 = 0.0;
    let mut t81: f32 = 0.0;
    let mut t82: f32 = 0.0;
    let mut t83: f32 = 0.0;
    let mut t84: f32 = 0.0;
    let mut t85: f32 = 0.0;
    let mut t86: f32 = 0.0;
    let mut t87: f32 = 0.0;
    let mut t50: bool = false;
    let mut t59: f32 = 0.0;
    let mut t60: f32 = 0.0;
    let mut t61: f32 = 0.0;
    let mut t62: f32 = 0.0;
    let mut t63: f32 = 0.0;
    let mut t64: f32 = 0.0;
    let mut t65: f32 = 0.0;
    let mut t66: f32 = 0.0;
    let mut t67: f32 = 0.0;
    let mut t51: bool = false;
    let mut t52: f32 = 0.0;
    let mut t53: f32 = 0.0;
    let mut t54: f32 = 0.0;
    let mut t55: f32 = 0.0;
    let mut t56: f32 = 0.0;
    let mut t57: f32 = 0.0;
    t1 = (v.state.vec(0x58)[0] - origin[0]);
    t2 = (v.state.vec(0x58)[1] - origin[1]);
    t3 = (v.state.vec(0x58)[2] - origin[2]);
    t7 = (t1 * t1);
    t8 = (t3 * t3);
    t9 = (t7 + t8);
    t10 = v.param(24);
    t11 = (t10 + 3.0_f32);
    t12 = (t11 * t11);
    t13 = !(t12 > t9);
    if t13 {
    } else {
        scratch[0] = axis[0];
        scratch[1] = axis[1];
        scratch[2] = axis[2];
        t14 = (axis[2] * 0.0_f32);
        t15 = (axis[1] * 0.0_f32);
        t16 = (axis[0] * 0.0_f32);
        t17 = (axis[2] - t15);
        t18 = (t15 - axis[0]);
        t19 = (t16 - t14);
        t20 = (t17 * t17);
        t21 = (t19 * t19);
        t22 = (t18 * t18);
        t23 = (t20 + t21);
        t24 = (t23 + t22);
        t25 = sqrt(t24);
        t26 = (t25 + 0.0010000000474974513_f32);
        t27 = (t18 / t26);
        t28 = (t19 / t26);
        t29 = (t17 / t26);
        t30 = (t27 * axis[1]);
        t31 = (t28 * axis[2]);
        t32 = (t29 * axis[2]);
        t33 = (t30 - t31);
        t34 = (t27 * axis[0]);
        t35 = (t28 * axis[0]);
        t36 = (t32 - t34);
        t37 = (t29 * axis[1]);
        t38 = (t35 - t37);
        t39 = (t1 * axis[0]);
        t40 = (t2 * axis[1]);
        t41 = (t39 + t40);
        t42 = (t3 * axis[2]);
        t43 = (t41 + t42);
        t44 = (t33 * t1);
        t45 = (t36 * t2);
        t46 = (t44 + t45);
        t47 = (t38 * t3);
        t48 = (t46 + t47);
        t49 = !(t43 > -2.5999999046325684_f32);
        if t49 {
        } else {
            t50 = !(2.5999999046325684_f32 > t43);
            if t50 {
            } else {
                t51 = !(0.800000011920929_f32 > t48);
                if t51 {
                } else {
                    geometry_contact(
                        v,
                        w,
                        "plane",
                        [origin[0], origin[1], origin[2]],
                        Some([t29, t28, t27]),
                        Response {
                            thickness: 0.4000000059604645_f32,
                            friction: 1.0_f32,
                            bounce: 1.5_f32,
                            correction: 1.0_f32,
                        },
                        0,
                    );
                }
                t52 = (t33 * 0.800000011920929_f32);
                t53 = (t36 * 0.800000011920929_f32);
                t54 = (t38 * 0.800000011920929_f32);
                t55 = (origin[0] + t52);
                t56 = (origin[1] + t53);
                t57 = (origin[2] + t54);
                geometry_contact(
                    v,
                    w,
                    "line",
                    [t55, t56, t57],
                    Some([axis[0], axis[1], axis[2]]),
                    Response {
                        thickness: 0.4000000059604645_f32,
                        friction: 1.0_f32,
                        bounce: 1.5_f32,
                        correction: 1.0_f32,
                    },
                    0,
                );
            }
        }
        t58 = !(0.800000011920929_f32 > t48);
        if t58 {
        } else {
            t59 = (axis[1] * 2.5999999046325684_f32);
            t60 = (axis[0] * 2.5999999046325684_f32);
            t61 = (origin[0] + t60);
            t62 = (axis[2] * 2.5999999046325684_f32);
            t63 = (origin[1] + t59);
            t64 = (origin[2] + t62);
            geometry_contact(
                v,
                w,
                "line",
                [t61, t63, t64],
                Some([t33, t36, t38]),
                Response {
                    thickness: 0.4000000059604645_f32,
                    friction: 1.0_f32,
                    bounce: 1.5_f32,
                    correction: 1.0_f32,
                },
                0,
            );
            t65 = (origin[0] - t60);
            t66 = (origin[1] - t59);
            t67 = (origin[2] - t62);
            geometry_contact(
                v,
                w,
                "line",
                [t65, t66, t67],
                Some([t33, t36, t38]),
                Response {
                    thickness: 0.4000000059604645_f32,
                    friction: 1.0_f32,
                    bounce: 1.5_f32,
                    correction: 1.0_f32,
                },
                0,
            );
        }
        t70 = (axis[0] * 2.5999999046325684_f32);
        t71 = (axis[2] * 2.5999999046325684_f32);
        t72 = (axis[1] * 2.5999999046325684_f32);
        t73 = (t33 * 0.800000011920929_f32);
        t74 = (t36 * 0.800000011920929_f32);
        t75 = (t38 * 0.800000011920929_f32);
        t76 = (t73 + origin[0]);
        t77 = (origin[2] + t75);
        t78 = (origin[1] + t74);
        t79 = (t76 + t70);
        t80 = (t77 + t71);
        t81 = (t78 + t72);
        geometry_contact(
            v,
            w,
            "point",
            [t79, t81, t80],
            None,
            Response {
                thickness: 0.4000000059604645_f32,
                friction: 1.0_f32,
                bounce: 1.5_f32,
                correction: 1.0_f32,
            },
            0,
        );
        t82 = (t73 + origin[0]);
        t83 = (origin[1] + t74);
        t84 = (origin[2] + t75);
        t85 = (t82 - t70);
        t86 = (t83 - t72);
        t87 = (t84 - t71);
        geometry_contact(
            v,
            w,
            "point",
            [t85, t86, t87],
            None,
            Response {
                thickness: 0.4000000059604645_f32,
                friction: 1.0_f32,
                bounce: 1.5_f32,
                correction: 1.0_f32,
            },
            0,
        );
    }
    return;
}
fn kind_2(v: &mut Vehicle, w: &mut World, origin: V3, axis: V3, scratch: &mut V3) {
    let mut t88: f32 = 0.0;
    let mut t89: f32 = 0.0;
    let mut t90: f32 = 0.0;
    let mut t94: f32 = 0.0;
    let mut t95: f32 = 0.0;
    let mut t96: f32 = 0.0;
    let mut t97: f32 = 0.0;
    let mut t98: f32 = 0.0;
    let mut t99: f32 = 0.0;
    let mut t100: bool = false;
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
    let mut t136: bool = false;
    let mut t161: bool = false;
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
    let mut t137: bool = false;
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
    let mut t138: bool = false;
    let mut t139: f32 = 0.0;
    let mut t140: f32 = 0.0;
    let mut t141: f32 = 0.0;
    let mut t142: f32 = 0.0;
    let mut t143: f32 = 0.0;
    let mut t144: f32 = 0.0;
    let mut t145: f32 = 0.0;
    let mut t146: f32 = 0.0;
    let mut t147: f32 = 0.0;
    let mut t148: f32 = 0.0;
    let mut t149: f32 = 0.0;
    let mut t150: f32 = 0.0;
    let mut t151: f32 = 0.0;
    let mut t152: f32 = 0.0;
    let mut t153: f32 = 0.0;
    let mut t154: f32 = 0.0;
    let mut t155: f32 = 0.0;
    let mut t156: f32 = 0.0;
    t88 = (v.state.vec(0x58)[0] - origin[0]);
    t89 = (v.state.vec(0x58)[1] - origin[1]);
    t90 = (v.state.vec(0x58)[2] - origin[2]);
    t94 = (t88 * t88);
    t95 = (t90 * t90);
    t96 = (t94 + t95);
    t97 = v.param(24);
    t98 = (t97 + 3.0_f32);
    t99 = (t98 * t98);
    t100 = !(t99 > t96);
    if t100 {
    } else {
        scratch[0] = axis[0];
        scratch[1] = axis[1];
        t101 = (axis[1] * 0.0_f32);
        scratch[2] = axis[2];
        t102 = (axis[0] * 0.0_f32);
        t103 = (t101 - axis[0]);
        t104 = (axis[2] * 0.0_f32);
        t105 = (axis[2] - t101);
        t106 = (t102 - t104);
        t107 = (t103 * t103);
        t108 = (t105 * t105);
        t109 = (t106 * t106);
        t110 = (t108 + t109);
        t111 = (t110 + t107);
        t112 = sqrt(t111);
        t113 = (t112 + 0.0010000000474974513_f32);
        t114 = (t105 / t113);
        t115 = (t106 / t113);
        t116 = (t103 / t113);
        t117 = (t114 * axis[1]);
        t118 = (t115 * axis[0]);
        t119 = (t114 * axis[2]);
        t120 = (t118 - t117);
        t121 = (t116 * axis[1]);
        t122 = (t116 * axis[0]);
        t123 = (t119 - t122);
        t124 = (t115 * axis[2]);
        t125 = (t121 - t124);
        t126 = (t88 * axis[0]);
        t127 = (t89 * axis[1]);
        t128 = (t88 * t125);
        t129 = (t126 + t127);
        t130 = (t90 * axis[2]);
        t131 = (t129 + t130);
        t132 = (t123 * t89);
        t133 = (t128 + t132);
        t134 = (t120 * t90);
        t135 = (t133 + t134);
        t136 = !(t131 > -2.5999999046325684_f32);
        if t136 {
        } else {
            t137 = !(2.5999999046325684_f32 > t131);
            if t137 {
            } else {
                t138 = !(0.800000011920929_f32 > t135);
                if t138 {
                } else {
                    geometry_contact(
                        v,
                        w,
                        "plane",
                        [origin[0], origin[1], origin[2]],
                        Some([t114, t115, t116]),
                        Response {
                            thickness: 0.800000011920929_f32,
                            friction: 1.0_f32,
                            bounce: 0.05000000074505806_f32,
                            correction: 0.05000000074505806_f32,
                        },
                        0,
                    );
                }
                t139 = (t125 * 0.800000011920929_f32);
                t140 = (t114 * 0.4000000059604645_f32);
                t141 = (t115 * 0.4000000059604645_f32);
                t142 = (t116 * 0.4000000059604645_f32);
                t143 = (t123 * 0.800000011920929_f32);
                t144 = (t120 * 0.800000011920929_f32);
                t145 = (t139 + origin[0]);
                t146 = (origin[1] + t143);
                t147 = (origin[2] + t144);
                t148 = (t145 + t140);
                t149 = (t146 + t141);
                t150 = (t147 + t142);
                geometry_contact(
                    v,
                    w,
                    "line",
                    [t148, t149, t150],
                    Some([axis[0], axis[1], axis[2]]),
                    Response {
                        thickness: 0.4000000059604645_f32,
                        friction: 1.0_f32,
                        bounce: 0.05000000074505806_f32,
                        correction: 0.05000000074505806_f32,
                    },
                    0,
                );
                t151 = (t139 + origin[0]);
                t152 = (origin[1] + t143);
                t153 = (origin[2] + t144);
                t154 = (t151 - t140);
                t155 = (t152 - t141);
                t156 = (t153 - t142);
                geometry_contact(
                    v,
                    w,
                    "line",
                    [t154, t155, t156],
                    Some([axis[0], axis[1], axis[2]]),
                    Response {
                        thickness: 0.4000000059604645_f32,
                        friction: 1.0_f32,
                        bounce: 0.05000000074505806_f32,
                        correction: 0.05000000074505806_f32,
                    },
                    0,
                );
            }
        }
        t161 = !(0.800000011920929_f32 > t135);
        if t161 {
        } else {
            t162 = (axis[0] * 2.5999999046325684_f32);
            t163 = (t114 * 0.4000000059604645_f32);
            t164 = (t115 * 0.4000000059604645_f32);
            t165 = (t116 * 0.4000000059604645_f32);
            t166 = (axis[1] * 2.5999999046325684_f32);
            t167 = (axis[2] * 2.5999999046325684_f32);
            t168 = (t162 + origin[0]);
            t169 = (origin[1] + t166);
            t170 = (origin[2] + t167);
            t171 = (t168 + t163);
            t172 = (t169 + t164);
            t173 = (t170 + t165);
            geometry_contact(
                v,
                w,
                "line",
                [t171, t172, t173],
                Some([t125, t123, t120]),
                Response {
                    thickness: 0.4000000059604645_f32,
                    friction: 1.0_f32,
                    bounce: 0.05000000074505806_f32,
                    correction: 0.05000000074505806_f32,
                },
                0,
            );
            t174 = (origin[0] - t162);
            t175 = (origin[1] - t166);
            t176 = (origin[2] - t167);
            t177 = (t174 + t163);
            t178 = (t175 + t164);
            t179 = (t176 + t165);
            geometry_contact(
                v,
                w,
                "line",
                [t177, t178, t179],
                Some([t125, t123, t120]),
                Response {
                    thickness: 0.4000000059604645_f32,
                    friction: 1.0_f32,
                    bounce: 0.05000000074505806_f32,
                    correction: 0.05000000074505806_f32,
                },
                0,
            );
            t180 = (t162 + origin[0]);
            t181 = (origin[1] + t166);
            t182 = (origin[2] + t167);
            t183 = (t180 - t163);
            t184 = (t181 - t164);
            t185 = (t182 - t165);
            geometry_contact(
                v,
                w,
                "line",
                [t183, t184, t185],
                Some([t125, t123, t120]),
                Response {
                    thickness: 0.4000000059604645_f32,
                    friction: 1.0_f32,
                    bounce: 0.05000000074505806_f32,
                    correction: 0.05000000074505806_f32,
                },
                0,
            );
            t186 = (origin[0] - t162);
            t187 = (origin[1] - t166);
            t188 = (origin[2] - t167);
            t189 = (t186 - t163);
            t190 = (t187 - t164);
            t191 = (t188 - t165);
            geometry_contact(
                v,
                w,
                "line",
                [t189, t190, t191],
                Some([t125, t123, t120]),
                Response {
                    thickness: 0.4000000059604645_f32,
                    friction: 1.0_f32,
                    bounce: 0.05000000074505806_f32,
                    correction: 0.05000000074505806_f32,
                },
                0,
            );
        }
        t196 = (t115 * 0.4000000059604645_f32);
        t197 = (t116 * 0.4000000059604645_f32);
        t198 = (t114 * 0.4000000059604645_f32);
        t199 = (axis[1] * 2.5999999046325684_f32);
        t200 = (axis[2] * 2.5999999046325684_f32);
        t201 = (t125 * 0.800000011920929_f32);
        t202 = (t123 * 0.800000011920929_f32);
        t203 = (axis[0] * 2.5999999046325684_f32);
        t204 = (t201 + origin[0]);
        t205 = (t120 * 0.800000011920929_f32);
        t206 = (origin[2] + t205);
        t207 = (origin[1] + t202);
        t208 = (t204 + t203);
        t209 = (t206 + t200);
        t210 = (t207 + t199);
        t211 = (t208 + t198);
        t212 = (t209 + t197);
        t213 = (t210 + t196);
        geometry_contact(
            v,
            w,
            "point",
            [t211, t213, t212],
            None,
            Response {
                thickness: 0.4000000059604645_f32,
                friction: 1.0_f32,
                bounce: 0.05000000074505806_f32,
                correction: 0.05000000074505806_f32,
            },
            0,
        );
        t214 = (t201 + origin[0]);
        t215 = (origin[1] + t202);
        t216 = (origin[2] + t205);
        t217 = (t214 - t203);
        t218 = (t215 - t199);
        t219 = (t216 - t200);
        t220 = (t217 + t198);
        t221 = (t218 + t196);
        t222 = (t219 + t197);
        geometry_contact(
            v,
            w,
            "point",
            [t220, t221, t222],
            None,
            Response {
                thickness: 0.4000000059604645_f32,
                friction: 1.0_f32,
                bounce: 0.05000000074505806_f32,
                correction: 0.05000000074505806_f32,
            },
            0,
        );
        t223 = (t201 + origin[0]);
        t224 = (origin[1] + t202);
        t225 = (origin[2] + t205);
        t226 = (t223 + t203);
        t227 = (t224 + t199);
        t228 = (t225 + t200);
        t229 = (t226 - t198);
        t230 = (t227 - t196);
        t231 = (t228 - t197);
        geometry_contact(
            v,
            w,
            "point",
            [t229, t230, t231],
            None,
            Response {
                thickness: 0.4000000059604645_f32,
                friction: 1.0_f32,
                bounce: 0.05000000074505806_f32,
                correction: 0.05000000074505806_f32,
            },
            0,
        );
        t232 = (origin[0] + t201);
        t233 = (origin[1] + t202);
        t234 = (origin[2] + t205);
        t235 = (t232 - t203);
        t236 = (t233 - t199);
        t237 = (t234 - t200);
        t238 = (t235 - t198);
        t239 = (t236 - t196);
        t240 = (t237 - t197);
        geometry_contact(
            v,
            w,
            "point",
            [t238, t239, t240],
            None,
            Response {
                thickness: 0.4000000059604645_f32,
                friction: 1.0_f32,
                bounce: 0.05000000074505806_f32,
                correction: 0.05000000074505806_f32,
            },
            0,
        );
    }
    return;
}
fn kind_3(v: &mut Vehicle, w: &mut World, origin: V3, axis: V3, scratch: &mut V3) {
    let mut t241: f32 = 0.0;
    let mut t242: f32 = 0.0;
    let mut t243: f32 = 0.0;
    let mut t247: f32 = 0.0;
    let mut t248: f32 = 0.0;
    let mut t249: f32 = 0.0;
    let mut t250: f32 = 0.0;
    let mut t251: f32 = 0.0;
    let mut t252: f32 = 0.0;
    let mut t253: bool = false;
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
    let mut t276: f32 = 0.0;
    let mut t277: f32 = 0.0;
    let mut t278: f32 = 0.0;
    let mut t279: f32 = 0.0;
    let mut t280: f32 = 0.0;
    let mut t281: f32 = 0.0;
    let mut t282: f32 = 0.0;
    let mut t283: f32 = 0.0;
    let mut t284: f32 = 0.0;
    let mut t285: f32 = 0.0;
    let mut t286: f32 = 0.0;
    let mut t287: f32 = 0.0;
    let mut t288: f32 = 0.0;
    let mut t289: bool = false;
    let mut t314: bool = false;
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
    let mut t290: bool = false;
    let mut t315: f32 = 0.0;
    let mut t316: f32 = 0.0;
    let mut t317: f32 = 0.0;
    let mut t318: f32 = 0.0;
    let mut t319: f32 = 0.0;
    let mut t320: f32 = 0.0;
    let mut t321: f32 = 0.0;
    let mut t322: f32 = 0.0;
    let mut t323: f32 = 0.0;
    let mut t324: f32 = 0.0;
    let mut t325: f32 = 0.0;
    let mut t326: f32 = 0.0;
    let mut t327: f32 = 0.0;
    let mut t328: f32 = 0.0;
    let mut t329: f32 = 0.0;
    let mut t330: f32 = 0.0;
    let mut t331: f32 = 0.0;
    let mut t332: f32 = 0.0;
    let mut t333: f32 = 0.0;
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
    let mut t291: bool = false;
    let mut t292: f32 = 0.0;
    let mut t293: f32 = 0.0;
    let mut t294: f32 = 0.0;
    let mut t295: f32 = 0.0;
    let mut t296: f32 = 0.0;
    let mut t297: f32 = 0.0;
    let mut t298: f32 = 0.0;
    let mut t299: f32 = 0.0;
    let mut t300: f32 = 0.0;
    let mut t301: f32 = 0.0;
    let mut t302: f32 = 0.0;
    let mut t303: f32 = 0.0;
    let mut t304: f32 = 0.0;
    let mut t305: f32 = 0.0;
    let mut t306: f32 = 0.0;
    let mut t307: f32 = 0.0;
    let mut t308: f32 = 0.0;
    let mut t309: f32 = 0.0;
    t241 = (v.state.vec(0x58)[0] - origin[0]);
    t242 = (v.state.vec(0x58)[1] - origin[1]);
    t243 = (v.state.vec(0x58)[2] - origin[2]);
    t247 = (t241 * t241);
    t248 = (t243 * t243);
    t249 = (t247 + t248);
    t250 = v.param(24);
    t251 = (t250 + 2.0_f32);
    t252 = (t251 * t251);
    t253 = !(t252 > t249);
    if t253 {
    } else {
        scratch[0] = axis[0];
        scratch[1] = axis[1];
        t254 = (axis[1] * 0.0_f32);
        scratch[2] = axis[2];
        t255 = (axis[0] * 0.0_f32);
        t256 = (t254 - axis[0]);
        t257 = (axis[2] * 0.0_f32);
        t258 = (axis[2] - t254);
        t259 = (t255 - t257);
        t260 = (t256 * t256);
        t261 = (t258 * t258);
        t262 = (t259 * t259);
        t263 = (t261 + t262);
        t264 = (t263 + t260);
        t265 = sqrt(t264);
        t266 = (t265 + 0.0010000000474974513_f32);
        t267 = (t259 / t266);
        t268 = (t258 / t266);
        t269 = (t256 / t266);
        t270 = (t267 * axis[0]);
        t271 = (t268 * axis[1]);
        t272 = (t268 * axis[2]);
        t273 = (t270 - t271);
        t274 = (t269 * axis[1]);
        t275 = (t269 * axis[0]);
        t276 = (t272 - t275);
        t277 = (t267 * axis[2]);
        t278 = (t274 - t277);
        t279 = (t241 * axis[0]);
        t280 = (t242 * axis[1]);
        t281 = (t241 * t278);
        t282 = (t279 + t280);
        t283 = (t243 * axis[2]);
        t284 = (t282 + t283);
        t285 = (t242 * t276);
        t286 = (t281 + t285);
        t287 = (t243 * t273);
        t288 = (t286 + t287);
        t289 = !(t284 > -1.600000023841858_f32);
        if t289 {
        } else {
            t290 = !(1.600000023841858_f32 > t284);
            if t290 {
            } else {
                t291 = !(0.800000011920929_f32 > t288);
                if t291 {
                } else {
                    geometry_contact(
                        v,
                        w,
                        "plane",
                        [origin[0], origin[1], origin[2]],
                        Some([t268, t267, t269]),
                        Response {
                            thickness: 0.800000011920929_f32,
                            friction: 1.0_f32,
                            bounce: 0.10000000149011612_f32,
                            correction: 0.009999999776482582_f32,
                        },
                        0,
                    );
                }
                t292 = (t278 * 0.800000011920929_f32);
                t293 = (t268 * 0.4000000059604645_f32);
                t294 = (t267 * 0.4000000059604645_f32);
                t295 = (t269 * 0.4000000059604645_f32);
                t296 = (t276 * 0.800000011920929_f32);
                t297 = (t273 * 0.800000011920929_f32);
                t298 = (t292 + origin[0]);
                t299 = (origin[1] + t296);
                t300 = (origin[2] + t297);
                t301 = (t298 + t293);
                t302 = (t299 + t294);
                t303 = (t300 + t295);
                geometry_contact(
                    v,
                    w,
                    "line",
                    [t301, t302, t303],
                    Some([axis[0], axis[1], axis[2]]),
                    Response {
                        thickness: 0.4000000059604645_f32,
                        friction: 1.0_f32,
                        bounce: 0.10000000149011612_f32,
                        correction: 0.009999999776482582_f32,
                    },
                    0,
                );
                t304 = (origin[0] + t292);
                t305 = (origin[1] + t296);
                t306 = (origin[2] + t297);
                t307 = (t304 - t293);
                t308 = (t305 - t294);
                t309 = (t306 - t295);
                geometry_contact(
                    v,
                    w,
                    "line",
                    [t307, t308, t309],
                    Some([axis[0], axis[1], axis[2]]),
                    Response {
                        thickness: 0.4000000059604645_f32,
                        friction: 1.0_f32,
                        bounce: 0.10000000149011612_f32,
                        correction: 0.009999999776482582_f32,
                    },
                    0,
                );
            }
        }
        t314 = !(0.800000011920929_f32 > t288);
        if t314 {
        } else {
            t315 = (axis[0] * 1.600000023841858_f32);
            t316 = (t268 * 0.4000000059604645_f32);
            t317 = (t267 * 0.4000000059604645_f32);
            t318 = (t269 * 0.4000000059604645_f32);
            t319 = (axis[1] * 1.600000023841858_f32);
            t320 = (axis[2] * 1.600000023841858_f32);
            t321 = (origin[0] + t315);
            t322 = (origin[1] + t319);
            t323 = (origin[2] + t320);
            t324 = (t321 + t316);
            t325 = (t322 + t317);
            t326 = (t323 + t318);
            geometry_contact(
                v,
                w,
                "line",
                [t324, t325, t326],
                Some([t278, t276, t273]),
                Response {
                    thickness: 0.4000000059604645_f32,
                    friction: 1.0_f32,
                    bounce: 0.10000000149011612_f32,
                    correction: 0.009999999776482582_f32,
                },
                0,
            );
            t327 = (origin[0] - t315);
            t328 = (origin[1] - t319);
            t329 = (origin[2] - t320);
            t330 = (t327 + t316);
            t331 = (t328 + t317);
            t332 = (t329 + t318);
            geometry_contact(
                v,
                w,
                "line",
                [t330, t331, t332],
                Some([t278, t276, t273]),
                Response {
                    thickness: 0.4000000059604645_f32,
                    friction: 1.0_f32,
                    bounce: 0.10000000149011612_f32,
                    correction: 0.009999999776482582_f32,
                },
                0,
            );
            t333 = (origin[0] + t315);
            t334 = (origin[1] + t319);
            t335 = (origin[2] + t320);
            t336 = (t333 - t316);
            t337 = (t334 - t317);
            t338 = (t335 - t318);
            geometry_contact(
                v,
                w,
                "line",
                [t336, t337, t338],
                Some([t278, t276, t273]),
                Response {
                    thickness: 0.4000000059604645_f32,
                    friction: 1.0_f32,
                    bounce: 0.10000000149011612_f32,
                    correction: 0.009999999776482582_f32,
                },
                0,
            );
            t339 = (origin[0] - t315);
            t340 = (origin[1] - t319);
            t341 = (origin[2] - t320);
            t342 = (t339 - t316);
            t343 = (t340 - t317);
            t344 = (t341 - t318);
            geometry_contact(
                v,
                w,
                "line",
                [t342, t343, t344],
                Some([t278, t276, t273]),
                Response {
                    thickness: 0.4000000059604645_f32,
                    friction: 1.0_f32,
                    bounce: 0.10000000149011612_f32,
                    correction: 0.009999999776482582_f32,
                },
                0,
            );
        }
        t349 = (t267 * 0.4000000059604645_f32);
        t350 = (t269 * 0.4000000059604645_f32);
        t351 = (t268 * 0.4000000059604645_f32);
        t352 = (axis[1] * 1.600000023841858_f32);
        t353 = (axis[2] * 1.600000023841858_f32);
        t354 = (t278 * 0.800000011920929_f32);
        t355 = (axis[0] * 1.600000023841858_f32);
        t356 = (t276 * 0.800000011920929_f32);
        t357 = (origin[0] + t354);
        t358 = (t273 * 0.800000011920929_f32);
        t359 = (t357 + t355);
        t360 = (origin[2] + t358);
        t361 = (origin[1] + t356);
        t362 = (t359 + t351);
        t363 = (t360 + t353);
        t364 = (t361 + t352);
        t365 = (t363 + t350);
        t366 = (t364 + t349);
        geometry_contact(
            v,
            w,
            "point",
            [t362, t366, t365],
            None,
            Response {
                thickness: 0.4000000059604645_f32,
                friction: 1.0_f32,
                bounce: 0.10000000149011612_f32,
                correction: 0.009999999776482582_f32,
            },
            0,
        );
        t367 = (origin[0] + t354);
        t368 = (origin[1] + t356);
        t369 = (origin[2] + t358);
        t370 = (t367 - t355);
        t371 = (t368 - t352);
        t372 = (t369 - t353);
        t373 = (t370 + t351);
        t374 = (t371 + t349);
        t375 = (t372 + t350);
        geometry_contact(
            v,
            w,
            "point",
            [t373, t374, t375],
            None,
            Response {
                thickness: 0.4000000059604645_f32,
                friction: 1.0_f32,
                bounce: 0.10000000149011612_f32,
                correction: 0.009999999776482582_f32,
            },
            0,
        );
        t376 = (origin[0] + t354);
        t377 = (origin[1] + t356);
        t378 = (origin[2] + t358);
        t379 = (t376 + t355);
        t380 = (t377 + t352);
        t381 = (t378 + t353);
        t382 = (t379 - t351);
        t383 = (t380 - t349);
        t384 = (t381 - t350);
        geometry_contact(
            v,
            w,
            "point",
            [t382, t383, t384],
            None,
            Response {
                thickness: 0.4000000059604645_f32,
                friction: 1.0_f32,
                bounce: 0.10000000149011612_f32,
                correction: 0.009999999776482582_f32,
            },
            0,
        );
        t385 = (t354 + origin[0]);
        t386 = (origin[1] + t356);
        t387 = (origin[2] + t358);
        t388 = (t385 - t355);
        t389 = (t386 - t352);
        t390 = (t387 - t353);
        t391 = (t388 - t351);
        t392 = (t389 - t349);
        t393 = (t390 - t350);
        geometry_contact(
            v,
            w,
            "point",
            [t391, t392, t393],
            None,
            Response {
                thickness: 0.4000000059604645_f32,
                friction: 1.0_f32,
                bounce: 0.10000000149011612_f32,
                correction: 0.009999999776482582_f32,
            },
            0,
        );
    }
    return;
}
fn kind_4(v: &mut Vehicle, w: &mut World, origin: V3, axis: V3, scratch: &mut V3) {
    let mut t394: f32 = 0.0;
    let mut t395: f32 = 0.0;
    let mut t396: f32 = 0.0;
    let mut t400: f32 = 0.0;
    let mut t401: f32 = 0.0;
    let mut t402: f32 = 0.0;
    let mut t403: f32 = 0.0;
    let mut t404: f32 = 0.0;
    let mut t405: f32 = 0.0;
    let mut t406: bool = false;
    let mut t407: f32 = 0.0;
    let mut t408: f32 = 0.0;
    let mut t409: f32 = 0.0;
    let mut t410: f32 = 0.0;
    let mut t411: bool = false;
    let mut t412: f32 = 0.0;
    let mut t413: f32 = 0.0;
    let mut t414: f32 = 0.0;
    t394 = (v.state.vec(0x58)[0] - origin[0]);
    t395 = (v.state.vec(0x58)[1] - origin[1]);
    t396 = (v.state.vec(0x58)[2] - origin[2]);
    t400 = (t396 * t396);
    t401 = v.param(24);
    t402 = (t401 + 4.0_f32);
    t403 = (t394 * t394);
    t404 = (t403 + t400);
    t405 = (t402 * t402);
    t406 = !(t405 > t404);
    if t406 {
    } else {
        t407 = (t394 * 0.0_f32);
        t408 = (t396 * 0.0_f32);
        t409 = (t407 + t395);
        t410 = (t409 + t408);
        t411 = !(12.0_f32 > t410);
        if t411 {
        } else {
            geometry_contact(
                v,
                w,
                "line",
                [origin[0], origin[1], origin[2]],
                Some([0.0_f32, 1.0_f32, 0.0_f32]),
                Response {
                    thickness: 0.30000001192092896_f32,
                    friction: 1.5_f32,
                    bounce: 1.0_f32,
                    correction: 1.0_f32,
                },
                0,
            );
        }
        t412 = (origin[1] + 12.0_f32);
        t413 = (origin[2] + 0.0_f32);
        t414 = (origin[0] + 0.0_f32);
        geometry_contact(
            v,
            w,
            "point",
            [t414, t412, t413],
            None,
            Response {
                thickness: 4.0_f32,
                friction: 1.0_f32,
                bounce: 0.20000000298023224_f32,
                correction: 0.0_f32,
            },
            0,
        );
    }
    return;
}
fn kind_5(v: &mut Vehicle, w: &mut World, origin: V3, axis: V3, scratch: &mut V3) {
    let mut t415: f32 = 0.0;
    let mut t416: f32 = 0.0;
    let mut t417: f32 = 0.0;
    let mut t421: f32 = 0.0;
    let mut t422: f32 = 0.0;
    let mut t423: f32 = 0.0;
    let mut t424: f32 = 0.0;
    let mut t425: f32 = 0.0;
    let mut t426: f32 = 0.0;
    let mut t427: bool = false;
    let mut t428: f32 = 0.0;
    let mut t429: f32 = 0.0;
    let mut t430: f32 = 0.0;
    let mut t431: f32 = 0.0;
    let mut t432: bool = false;
    let mut t433: f32 = 0.0;
    let mut t434: f32 = 0.0;
    let mut t435: f32 = 0.0;
    t415 = (v.state.vec(0x58)[0] - origin[0]);
    t416 = (v.state.vec(0x58)[1] - origin[1]);
    t417 = (v.state.vec(0x58)[2] - origin[2]);
    t421 = (t417 * t417);
    t422 = v.param(24);
    t423 = (t422 + 4.0_f32);
    t424 = (t415 * t415);
    t425 = (t424 + t421);
    t426 = (t423 * t423);
    t427 = !(t426 > t425);
    if t427 {
    } else {
        t428 = (t415 * 0.0_f32);
        t429 = (t417 * 0.0_f32);
        t430 = (t428 + t416);
        t431 = (t430 + t429);
        t432 = !(10.0_f32 > t431);
        if t432 {
        } else {
            geometry_contact(
                v,
                w,
                "line",
                [origin[0], origin[1], origin[2]],
                Some([0.0_f32, 1.0_f32, 0.0_f32]),
                Response {
                    thickness: 0.30000001192092896_f32,
                    friction: 1.5_f32,
                    bounce: 1.0_f32,
                    correction: 1.0_f32,
                },
                0,
            );
        }
        t433 = (origin[1] + 10.0_f32);
        t434 = (origin[2] + 0.0_f32);
        t435 = (origin[0] + 0.0_f32);
        geometry_contact(
            v,
            w,
            "point",
            [t435, t433, t434],
            None,
            Response {
                thickness: 4.0_f32,
                friction: 1.0_f32,
                bounce: 0.20000000298023224_f32,
                correction: 0.0_f32,
            },
            0,
        );
    }
    return;
}
fn kind_6(v: &mut Vehicle, w: &mut World, origin: V3, axis: V3, scratch: &mut V3) {
    let mut t436: f32 = 0.0;
    let mut t438: f32 = 0.0;
    let mut t442: f32 = 0.0;
    let mut t443: f32 = 0.0;
    let mut t444: f32 = 0.0;
    let mut t445: f32 = 0.0;
    let mut t446: f32 = 0.0;
    let mut t447: f32 = 0.0;
    let mut t448: bool = false;
    let mut t449: f32 = 0.0;
    let mut t450: f32 = 0.0;
    let mut t451: f32 = 0.0;
    t436 = (v.state.vec(0x58)[0] - origin[0]);
    t438 = (v.state.vec(0x58)[2] - origin[2]);
    t442 = (t436 * t436);
    t443 = (t438 * t438);
    t444 = (t442 + t443);
    t445 = v.param(24);
    t446 = (t445 + 2.5_f32);
    t447 = (t446 * t446);
    t448 = !(t447 > t444);
    if t448 {
    } else {
        t449 = (origin[0] + 0.0_f32);
        t450 = (origin[1] + 0.5_f32);
        t451 = (origin[2] + 0.0_f32);
        geometry_contact(
            v,
            w,
            "point",
            [t449, t450, t451],
            None,
            Response {
                thickness: 3.0_f32,
                friction: 1.0_f32,
                bounce: 0.20000000298023224_f32,
                correction: 0.0_f32,
            },
            0,
        );
    }
    return;
}
fn kind_7(v: &mut Vehicle, w: &mut World, origin: V3, axis: V3, scratch: &mut V3) {
    let mut t452: f32 = 0.0;
    let mut t453: f32 = 0.0;
    let mut t454: f32 = 0.0;
    let mut t458: f32 = 0.0;
    let mut t459: f32 = 0.0;
    let mut t460: f32 = 0.0;
    let mut t461: f32 = 0.0;
    let mut t462: f32 = 0.0;
    let mut t463: f32 = 0.0;
    let mut t464: bool = false;
    let mut t465: f32 = 0.0;
    let mut t466: f32 = 0.0;
    let mut t467: f32 = 0.0;
    let mut t468: f32 = 0.0;
    let mut t469: bool = false;
    let mut t470: f32 = 0.0;
    let mut t471: f32 = 0.0;
    let mut t472: f32 = 0.0;
    t452 = (v.state.vec(0x58)[0] - origin[0]);
    t453 = (v.state.vec(0x58)[1] - origin[1]);
    t454 = (v.state.vec(0x58)[2] - origin[2]);
    t458 = (t452 * t452);
    t459 = (t454 * t454);
    t460 = (t458 + t459);
    t461 = v.param(24);
    t462 = (t461 + 0.15000000596046448_f32);
    t463 = (t462 * t462);
    t464 = !(t463 > t460);
    if t464 {
    } else {
        t465 = (t452 * 0.0_f32);
        t466 = (t454 * 0.0_f32);
        t467 = (t465 + t453);
        t468 = (t467 + t466);
        t469 = !(5.0_f32 > t468);
        if t469 {
        } else {
            geometry_contact(
                v,
                w,
                "line",
                [origin[0], origin[1], origin[2]],
                Some([0.0_f32, 1.0_f32, 0.0_f32]),
                Response {
                    thickness: 0.15000000596046448_f32,
                    friction: 1.5_f32,
                    bounce: 1.2000000476837158_f32,
                    correction: 1.0_f32,
                },
                0,
            );
        }
        t470 = (origin[1] + 5.0_f32);
        t471 = (origin[2] + 0.0_f32);
        t472 = (origin[0] + 0.0_f32);
        geometry_contact(
            v,
            w,
            "point",
            [t472, t470, t471],
            None,
            Response {
                thickness: 0.15000000596046448_f32,
                friction: 1.5_f32,
                bounce: 1.2000000476837158_f32,
                correction: 1.0_f32,
            },
            0,
        );
    }
    return;
}
fn kind_8(v: &mut Vehicle, w: &mut World, origin: V3, axis: V3, scratch: &mut V3) {
    let mut t473: f32 = 0.0;
    let mut t474: f32 = 0.0;
    let mut t475: f32 = 0.0;
    let mut t479: f32 = 0.0;
    let mut t480: f32 = 0.0;
    let mut t481: f32 = 0.0;
    let mut t482: f32 = 0.0;
    let mut t483: f32 = 0.0;
    let mut t484: f32 = 0.0;
    let mut t485: bool = false;
    let mut t486: f32 = 0.0;
    let mut t487: f32 = 0.0;
    let mut t488: f32 = 0.0;
    let mut t489: f32 = 0.0;
    let mut t490: bool = false;
    let mut t491: f32 = 0.0;
    let mut t492: f32 = 0.0;
    let mut t493: f32 = 0.0;
    t473 = (v.state.vec(0x58)[0] - origin[0]);
    t474 = (v.state.vec(0x58)[1] - origin[1]);
    t475 = (v.state.vec(0x58)[2] - origin[2]);
    t479 = (t473 * t473);
    t480 = (t475 * t475);
    t481 = (t479 + t480);
    t482 = v.param(24);
    t483 = (t482 + 0.15000000596046448_f32);
    t484 = (t483 * t483);
    t485 = !(t484 > t481);
    if t485 {
    } else {
        t486 = (t473 * 0.0_f32);
        t487 = (t475 * 0.0_f32);
        t488 = (t486 + t474);
        t489 = (t488 + t487);
        t490 = !(5.0_f32 > t489);
        if t490 {
        } else {
            geometry_contact(
                v,
                w,
                "line",
                [origin[0], origin[1], origin[2]],
                Some([0.0_f32, 1.0_f32, 0.0_f32]),
                Response {
                    thickness: 0.15000000596046448_f32,
                    friction: 1.5_f32,
                    bounce: 1.2000000476837158_f32,
                    correction: 1.0_f32,
                },
                0,
            );
        }
        t491 = (origin[1] + 5.0_f32);
        t492 = (origin[2] + 0.0_f32);
        t493 = (origin[0] + 0.0_f32);
        geometry_contact(
            v,
            w,
            "point",
            [t493, t491, t492],
            None,
            Response {
                thickness: 0.15000000596046448_f32,
                friction: 1.5_f32,
                bounce: 1.2000000476837158_f32,
                correction: 1.0_f32,
            },
            0,
        );
    }
    return;
}
fn kind_9(v: &mut Vehicle, w: &mut World, origin: V3, axis: V3, scratch: &mut V3) {
    let mut t494: f32 = 0.0;
    let mut t496: f32 = 0.0;
    let mut t500: f32 = 0.0;
    let mut t501: f32 = 0.0;
    let mut t502: f32 = 0.0;
    let mut t503: f32 = 0.0;
    let mut t504: f32 = 0.0;
    let mut t505: f32 = 0.0;
    let mut t506: bool = false;
    let mut t507: f32 = 0.0;
    let mut t508: f32 = 0.0;
    let mut t509: f32 = 0.0;
    t494 = (v.state.vec(0x58)[0] - origin[0]);
    t496 = (v.state.vec(0x58)[2] - origin[2]);
    t500 = (t494 * t494);
    t501 = (t496 * t496);
    t502 = (t500 + t501);
    t503 = v.param(24);
    t504 = (t503 + 1.5_f32);
    t505 = (t504 * t504);
    t506 = !(t505 > t502);
    if t506 {
    } else {
        t507 = (origin[0] - 0.0_f32);
        t508 = (origin[1] - 0.800000011920929_f32);
        t509 = (origin[2] - 0.0_f32);
        geometry_contact(
            v,
            w,
            "point",
            [t507, t508, t509],
            None,
            Response {
                thickness: 1.5_f32,
                friction: 1.0_f32,
                bounce: 0.30000001192092896_f32,
                correction: 0.029999999329447746_f32,
            },
            0,
        );
    }
    return;
}
fn kind_10(v: &mut Vehicle, w: &mut World, origin: V3, axis: V3, scratch: &mut V3) {
    let mut t510: f32 = 0.0;
    let mut t512: f32 = 0.0;
    let mut t516: f32 = 0.0;
    let mut t517: f32 = 0.0;
    let mut t518: f32 = 0.0;
    let mut t519: f32 = 0.0;
    let mut t520: f32 = 0.0;
    let mut t521: f32 = 0.0;
    let mut t522: bool = false;
    t510 = (v.state.vec(0x58)[0] - origin[0]);
    t512 = (v.state.vec(0x58)[2] - origin[2]);
    t516 = (t510 * t510);
    t517 = (t512 * t512);
    t518 = (t516 + t517);
    t519 = v.param(24);
    t520 = (t519 + 0.699999988079071_f32);
    t521 = (t520 * t520);
    t522 = !(t521 > t518);
    if t522 {
    } else {
        geometry_contact(
            v,
            w,
            "point",
            [origin[0], origin[1], origin[2]],
            None,
            Response {
                thickness: 0.699999988079071_f32,
                friction: 1.0_f32,
                bounce: 0.029999999329447746_f32,
                correction: 0.029999999329447746_f32,
            },
            0,
        );
    }
    return;
}
fn kind_11(v: &mut Vehicle, w: &mut World, origin: V3, axis: V3, scratch: &mut V3) {
    let mut t523: f32 = 0.0;
    let mut t524: f32 = 0.0;
    let mut t525: f32 = 0.0;
    let mut t529: f32 = 0.0;
    let mut t530: f32 = 0.0;
    let mut t531: f32 = 0.0;
    let mut t532: f32 = 0.0;
    let mut t533: f32 = 0.0;
    let mut t534: f32 = 0.0;
    let mut t535: bool = false;
    let mut t536: f32 = 0.0;
    let mut t537: f32 = 0.0;
    let mut t538: f32 = 0.0;
    let mut t539: f32 = 0.0;
    let mut t540: f32 = 0.0;
    let mut t541: f32 = 0.0;
    let mut t542: f32 = 0.0;
    let mut t543: f32 = 0.0;
    let mut t544: f32 = 0.0;
    let mut t545: f32 = 0.0;
    let mut t546: f32 = 0.0;
    let mut t547: f32 = 0.0;
    let mut t548: f32 = 0.0;
    let mut t549: f32 = 0.0;
    let mut t550: f32 = 0.0;
    let mut t551: f32 = 0.0;
    let mut t552: f32 = 0.0;
    let mut t553: f32 = 0.0;
    let mut t554: f32 = 0.0;
    let mut t555: f32 = 0.0;
    let mut t556: f32 = 0.0;
    let mut t557: f32 = 0.0;
    let mut t558: f32 = 0.0;
    let mut t559: f32 = 0.0;
    let mut t560: f32 = 0.0;
    let mut t561: f32 = 0.0;
    let mut t562: f32 = 0.0;
    let mut t563: f32 = 0.0;
    let mut t564: f32 = 0.0;
    let mut t565: f32 = 0.0;
    let mut t566: f32 = 0.0;
    let mut t567: f32 = 0.0;
    let mut t568: f32 = 0.0;
    let mut t569: f32 = 0.0;
    let mut t570: f32 = 0.0;
    let mut t571: f32 = 0.0;
    let mut t572: f32 = 0.0;
    let mut t573: f32 = 0.0;
    let mut t574: f32 = 0.0;
    let mut t575: f32 = 0.0;
    let mut t576: bool = false;
    let mut t613: bool = false;
    let mut t661: f32 = 0.0;
    let mut t662: f32 = 0.0;
    let mut t663: f32 = 0.0;
    let mut t664: f32 = 0.0;
    let mut t665: f32 = 0.0;
    let mut t666: f32 = 0.0;
    let mut t667: f32 = 0.0;
    let mut t668: f32 = 0.0;
    let mut t669: f32 = 0.0;
    let mut t670: f32 = 0.0;
    let mut t671: f32 = 0.0;
    let mut t672: f32 = 0.0;
    let mut t673: f32 = 0.0;
    let mut t674: f32 = 0.0;
    let mut t675: f32 = 0.0;
    let mut t676: f32 = 0.0;
    let mut t677: f32 = 0.0;
    let mut t678: f32 = 0.0;
    let mut t679: f32 = 0.0;
    let mut t680: f32 = 0.0;
    let mut t681: f32 = 0.0;
    let mut t682: f32 = 0.0;
    let mut t683: f32 = 0.0;
    let mut t684: f32 = 0.0;
    let mut t685: f32 = 0.0;
    let mut t686: f32 = 0.0;
    let mut t687: f32 = 0.0;
    let mut t688: f32 = 0.0;
    let mut t689: f32 = 0.0;
    let mut t690: f32 = 0.0;
    let mut t691: f32 = 0.0;
    let mut t692: f32 = 0.0;
    let mut t693: f32 = 0.0;
    let mut t694: f32 = 0.0;
    let mut t695: f32 = 0.0;
    let mut t696: f32 = 0.0;
    let mut t697: f32 = 0.0;
    let mut t698: f32 = 0.0;
    let mut t699: f32 = 0.0;
    let mut t700: f32 = 0.0;
    let mut t701: f32 = 0.0;
    let mut t702: f32 = 0.0;
    let mut t703: f32 = 0.0;
    let mut t704: f32 = 0.0;
    let mut t705: f32 = 0.0;
    let mut t706: f32 = 0.0;
    let mut t707: f32 = 0.0;
    let mut t708: f32 = 0.0;
    let mut t709: f32 = 0.0;
    let mut t577: bool = false;
    let mut t579: bool = false;
    let mut t581: f32 = 0.0;
    let mut t582: f32 = 0.0;
    let mut t583: f32 = 0.0;
    let mut t584: f32 = 0.0;
    let mut t585: f32 = 0.0;
    let mut t586: f32 = 0.0;
    let mut t587: f32 = 0.0;
    let mut t588: f32 = 0.0;
    let mut t589: f32 = 0.0;
    let mut t590: f32 = 0.0;
    let mut t591: f32 = 0.0;
    let mut t592: f32 = 0.0;
    let mut t593: f32 = 0.0;
    let mut t594: f32 = 0.0;
    let mut t595: f32 = 0.0;
    let mut t596: f32 = 0.0;
    let mut t597: f32 = 0.0;
    let mut t598: f32 = 0.0;
    let mut t599: f32 = 0.0;
    let mut t600: f32 = 0.0;
    let mut t601: f32 = 0.0;
    let mut t602: f32 = 0.0;
    let mut t603: f32 = 0.0;
    let mut t604: f32 = 0.0;
    let mut t605: f32 = 0.0;
    let mut t606: f32 = 0.0;
    let mut t607: f32 = 0.0;
    let mut t608: f32 = 0.0;
    let mut t609: f32 = 0.0;
    let mut t610: f32 = 0.0;
    let mut t614: bool = false;
    let mut t629: bool = false;
    let mut t578: bool = false;
    let mut t580: bool = false;
    let mut t615: bool = false;
    let mut t630: bool = false;
    let mut t645: bool = false;
    let mut t648: f32 = 0.0;
    let mut t649: f32 = 0.0;
    let mut t650: f32 = 0.0;
    let mut t651: f32 = 0.0;
    let mut t652: f32 = 0.0;
    let mut t653: f32 = 0.0;
    let mut t654: f32 = 0.0;
    let mut t655: f32 = 0.0;
    let mut t656: f32 = 0.0;
    let mut t657: f32 = 0.0;
    let mut t658: f32 = 0.0;
    let mut t659: f32 = 0.0;
    let mut t660: f32 = 0.0;
    let mut t616: f32 = 0.0;
    let mut t617: f32 = 0.0;
    let mut t618: f32 = 0.0;
    let mut t619: f32 = 0.0;
    let mut t620: f32 = 0.0;
    let mut t621: f32 = 0.0;
    let mut t622: f32 = 0.0;
    let mut t623: f32 = 0.0;
    let mut t624: f32 = 0.0;
    let mut t625: f32 = 0.0;
    let mut t626: f32 = 0.0;
    let mut t627: f32 = 0.0;
    let mut t628: f32 = 0.0;
    let mut t631: bool = false;
    let mut t646: bool = false;
    let mut t632: f32 = 0.0;
    let mut t633: f32 = 0.0;
    let mut t634: f32 = 0.0;
    let mut t635: f32 = 0.0;
    let mut t636: f32 = 0.0;
    let mut t637: f32 = 0.0;
    let mut t638: f32 = 0.0;
    let mut t639: f32 = 0.0;
    let mut t640: f32 = 0.0;
    let mut t641: f32 = 0.0;
    let mut t642: f32 = 0.0;
    let mut t643: f32 = 0.0;
    let mut t644: f32 = 0.0;
    let mut t647: f32 = 0.0;
    t523 = (v.state.vec(0x58)[0] - origin[0]);
    t524 = (v.state.vec(0x58)[1] - origin[1]);
    t525 = (v.state.vec(0x58)[2] - origin[2]);
    t529 = (t523 * t523);
    t530 = (t525 * t525);
    t531 = (t529 + t530);
    t532 = v.param(24);
    t533 = (t532 + 2.25_f32);
    t534 = (t533 * t533);
    t535 = !(t534 > t531);
    if t535 {
    } else {
        scratch[0] = axis[0];
        scratch[1] = axis[1];
        t536 = (axis[1] * 0.0_f32);
        scratch[2] = axis[2];
        t537 = (axis[0] * 0.0_f32);
        t538 = (t536 - axis[0]);
        t539 = (axis[2] * 0.0_f32);
        t540 = (axis[2] - t536);
        t541 = (t537 - t539);
        t542 = (t538 * t538);
        t543 = (t540 * t540);
        t544 = (t541 * t541);
        t545 = (t543 + t544);
        t546 = (t545 + t542);
        t547 = sqrt(t546);
        t548 = (t547 + 0.0010000000474974513_f32);
        t549 = (t541 / t548);
        t550 = (t540 / t548);
        t551 = (t538 / t548);
        t552 = (t549 * axis[0]);
        t553 = (t550 * axis[1]);
        t554 = (t550 * axis[2]);
        t555 = (t552 - t553);
        t556 = (t551 * axis[0]);
        t557 = (t551 * axis[1]);
        t558 = (t554 - t556);
        t559 = (t524 * t549);
        t560 = (t549 * axis[2]);
        t561 = (t557 - t560);
        t562 = (t523 * t550);
        t563 = (t559 + t562);
        t564 = (t525 * t551);
        t565 = (t563 + t564);
        t566 = (t523 * axis[0]);
        t567 = (t524 * axis[1]);
        t568 = (t566 + t567);
        t569 = (t524 * t558);
        t570 = (t523 * t561);
        t571 = (t525 * axis[2]);
        t572 = (t569 + t570);
        t573 = (t568 + t571);
        t574 = (t525 * t555);
        t575 = (t572 + t574);
        t576 = !(3.5999999046325684_f32 > t575);
        if t576 {
        } else {
            t577 = !(t565 > -1.5_f32);
            if t577 {
            } else {
                t578 = !(1.5_f32 > t565);
                if t578 {
                } else {
                    geometry_contact(
                        v,
                        w,
                        "plane",
                        [origin[0], origin[1], origin[2]],
                        Some([axis[0], axis[1], axis[2]]),
                        Response {
                            thickness: 1.5_f32,
                            friction: 1.0_f32,
                            bounce: 1.5_f32,
                            correction: 1.0_f32,
                        },
                        0,
                    );
                }
            }
            t579 = !(t573 > -1.5_f32);
            if t579 {
            } else {
                t580 = !(1.5_f32 > t573);
                if t580 {
                } else {
                    geometry_contact(
                        v,
                        w,
                        "plane",
                        [origin[0], origin[1], origin[2]],
                        Some([t550, t549, t551]),
                        Response {
                            thickness: 1.5_f32,
                            friction: 1.0_f32,
                            bounce: 1.5_f32,
                            correction: 1.0_f32,
                        },
                        0,
                    );
                }
            }
            t581 = (t550 * 1.5_f32);
            t582 = (t549 * 1.5_f32);
            t583 = (origin[0] + t581);
            t584 = (t551 * 1.5_f32);
            t585 = (origin[1] + t582);
            t586 = (axis[0] * 1.5_f32);
            t587 = (origin[2] + t584);
            t588 = (axis[1] * 1.5_f32);
            t589 = (axis[2] * 1.5_f32);
            t590 = (t583 + t586);
            t591 = (t585 + t588);
            t592 = (t587 + t589);
            geometry_contact(
                v,
                w,
                "line",
                [t590, t591, t592],
                Some([t561, t558, t555]),
                Response {
                    thickness: 0.0_f32,
                    friction: 1.0_f32,
                    bounce: 1.5_f32,
                    correction: 1.0_f32,
                },
                0,
            );
            t593 = (origin[0] - t581);
            t594 = (origin[1] - t582);
            t595 = (origin[2] - t584);
            t596 = (t593 + t586);
            t597 = (t594 + t588);
            t598 = (t595 + t589);
            geometry_contact(
                v,
                w,
                "line",
                [t596, t597, t598],
                Some([t561, t558, t555]),
                Response {
                    thickness: 0.0_f32,
                    friction: 1.0_f32,
                    bounce: 1.5_f32,
                    correction: 1.0_f32,
                },
                0,
            );
            t599 = (t581 + origin[0]);
            t600 = (origin[1] + t582);
            t601 = (origin[2] + t584);
            t602 = (t599 - t586);
            t603 = (t600 - t588);
            t604 = (t601 - t589);
            geometry_contact(
                v,
                w,
                "line",
                [t602, t603, t604],
                Some([t561, t558, t555]),
                Response {
                    thickness: 0.0_f32,
                    friction: 1.0_f32,
                    bounce: 1.5_f32,
                    correction: 1.0_f32,
                },
                0,
            );
            t605 = (origin[0] - t581);
            t606 = (origin[1] - t582);
            t607 = (origin[2] - t584);
            t608 = (t605 - t586);
            t609 = (t606 - t588);
            t610 = (t607 - t589);
            geometry_contact(
                v,
                w,
                "line",
                [t608, t609, t610],
                Some([t561, t558, t555]),
                Response {
                    thickness: 0.0_f32,
                    friction: 1.0_f32,
                    bounce: 1.5_f32,
                    correction: 1.0_f32,
                },
                0,
            );
        }
        t613 = !(t565 > -1.5_f32);
        if t613 {
            t614 = !(t573 > -1.5_f32);
            if t614 {
            } else {
                t615 = !(1.5_f32 > t573);
                if t615 {
                } else {
                    t616 = (t550 * 1.5_f32);
                    t617 = (t549 * 1.5_f32);
                    t618 = (t551 * 1.5_f32);
                    t619 = (t561 * 3.5999999046325684_f32);
                    t620 = (t558 * 3.5999999046325684_f32);
                    t621 = (t619 + origin[0]);
                    t622 = (t555 * 3.5999999046325684_f32);
                    t623 = (origin[1] + t620);
                    t624 = (t621 + t616);
                    t625 = (origin[2] + t622);
                    t626 = (t623 + t617);
                    t627 = (t625 + t618);
                    t628 = v.param(104);
                    geometry_contact(
                        v,
                        w,
                        "line",
                        [t624, t626, t627],
                        Some([axis[0], axis[1], axis[2]]),
                        Response {
                            thickness: 0.0_f32,
                            friction: t628,
                            bounce: 0.30000001192092896_f32,
                            correction: 0.029999999329447746_f32,
                        },
                        0,
                    );
                }
            }
        } else {
            t629 = !(1.5_f32 > t565);
            if t629 {
                t630 = !(t573 > -1.5_f32);
                if t630 {
                } else {
                    t631 = !(1.5_f32 > t573);
                    if t631 {
                    } else {
                        t632 = (t550 * 1.5_f32);
                        t633 = (t549 * 1.5_f32);
                        t634 = (t551 * 1.5_f32);
                        t635 = (t561 * 3.5999999046325684_f32);
                        t636 = (t558 * 3.5999999046325684_f32);
                        t637 = (t635 + origin[0]);
                        t638 = (t555 * 3.5999999046325684_f32);
                        t639 = (origin[1] + t636);
                        t640 = (t637 + t632);
                        t641 = (origin[2] + t638);
                        t642 = (t639 + t633);
                        t643 = (t641 + t634);
                        t644 = v.param(104);
                        geometry_contact(
                            v,
                            w,
                            "line",
                            [t640, t642, t643],
                            Some([axis[0], axis[1], axis[2]]),
                            Response {
                                thickness: 0.0_f32,
                                friction: t644,
                                bounce: 0.30000001192092896_f32,
                                correction: 0.029999999329447746_f32,
                            },
                            0,
                        );
                    }
                }
            } else {
                t645 = !(t573 > -1.5_f32);
                if t645 {
                } else {
                    t646 = !(1.5_f32 > t573);
                    if t646 {
                    } else {
                        t647 = v.param(104);
                        geometry_contact(
                            v,
                            w,
                            "plane",
                            [origin[0], origin[1], origin[2]],
                            Some([t561, t558, t555]),
                            Response {
                                thickness: 3.5999999046325684_f32,
                                friction: t647,
                                bounce: 0.30000001192092896_f32,
                                correction: 0.029999999329447746_f32,
                            },
                            0,
                        );
                    }
                }
                t648 = (axis[0] * 1.5_f32);
                t649 = (axis[1] * 1.5_f32);
                t650 = (axis[2] * 1.5_f32);
                t651 = (t561 * 3.5999999046325684_f32);
                t652 = (t558 * 3.5999999046325684_f32);
                t653 = (t555 * 3.5999999046325684_f32);
                t654 = (origin[0] + t651);
                t655 = (origin[1] + t652);
                t656 = (origin[2] + t653);
                t657 = (t654 + t648);
                t658 = (t655 + t649);
                t659 = (t656 + t650);
                t660 = v.param(104);
                geometry_contact(
                    v,
                    w,
                    "line",
                    [t657, t658, t659],
                    Some([t550, t549, t551]),
                    Response {
                        thickness: 0.0_f32,
                        friction: t660,
                        bounce: 0.30000001192092896_f32,
                        correction: 0.029999999329447746_f32,
                    },
                    0,
                );
            }
        }
        t661 = (axis[1] * 1.5_f32);
        t662 = (t549 * 1.5_f32);
        t663 = (t550 * 1.5_f32);
        t664 = (t551 * 1.5_f32);
        t665 = (axis[0] * 1.5_f32);
        t666 = (axis[2] * 1.5_f32);
        t667 = (t561 * 3.5999999046325684_f32);
        t668 = (t558 * 3.5999999046325684_f32);
        t669 = (t555 * 3.5999999046325684_f32);
        t670 = (origin[0] + t667);
        t671 = (origin[1] + t668);
        t672 = (origin[2] + t669);
        t673 = (t670 + t663);
        t674 = (t671 + t662);
        t675 = (t672 + t664);
        t676 = (t673 + t665);
        t677 = (t674 + t661);
        t678 = (t675 + t666);
        t679 = v.param(104);
        geometry_contact(
            v,
            w,
            "point",
            [t676, t677, t678],
            None,
            Response {
                thickness: 0.0_f32,
                friction: t679,
                bounce: 0.30000001192092896_f32,
                correction: 0.029999999329447746_f32,
            },
            0,
        );
        t680 = (t667 + origin[0]);
        t681 = (origin[1] + t668);
        t682 = (origin[2] + t669);
        t683 = (t680 - t663);
        t684 = (t681 - t662);
        t685 = (t682 - t664);
        t686 = (t683 + t665);
        t687 = (t684 + t661);
        t688 = (t685 + t666);
        t689 = v.param(104);
        geometry_contact(
            v,
            w,
            "point",
            [t686, t687, t688],
            None,
            Response {
                thickness: 0.0_f32,
                friction: t689,
                bounce: 0.30000001192092896_f32,
                correction: 0.029999999329447746_f32,
            },
            0,
        );
        t690 = (origin[0] + t667);
        t691 = (origin[1] + t668);
        t692 = (origin[2] + t669);
        t693 = (t690 + t663);
        t694 = (t691 + t662);
        t695 = (t692 + t664);
        t696 = (t693 - t665);
        t697 = (t694 - t661);
        t698 = (t695 - t666);
        t699 = v.param(104);
        geometry_contact(
            v,
            w,
            "point",
            [t696, t697, t698],
            None,
            Response {
                thickness: 0.0_f32,
                friction: t699,
                bounce: 0.30000001192092896_f32,
                correction: 0.029999999329447746_f32,
            },
            0,
        );
        t700 = (t667 + origin[0]);
        t701 = (origin[1] + t668);
        t702 = (origin[2] + t669);
        t703 = (t700 - t663);
        t704 = (t701 - t662);
        t705 = (t702 - t664);
        t706 = (t703 - t665);
        t707 = (t704 - t661);
        t708 = (t705 - t666);
        t709 = v.param(104);
        geometry_contact(
            v,
            w,
            "point",
            [t706, t707, t708],
            None,
            Response {
                thickness: 0.0_f32,
                friction: t709,
                bounce: 0.30000001192092896_f32,
                correction: 0.029999999329447746_f32,
            },
            0,
        );
    }
    return;
}
fn kind_12(v: &mut Vehicle, w: &mut World, origin: V3, axis: V3, scratch: &mut V3) {
    let mut t710: f32 = 0.0;
    let mut t711: f32 = 0.0;
    let mut t712: f32 = 0.0;
    let mut t716: f32 = 0.0;
    let mut t717: f32 = 0.0;
    let mut t718: f32 = 0.0;
    let mut t719: f32 = 0.0;
    let mut t720: f32 = 0.0;
    let mut t721: f32 = 0.0;
    let mut t722: bool = false;
    let mut t723: f32 = 0.0;
    let mut t724: f32 = 0.0;
    let mut t725: f32 = 0.0;
    let mut t726: f32 = 0.0;
    let mut t727: f32 = 0.0;
    let mut t728: f32 = 0.0;
    let mut t729: f32 = 0.0;
    let mut t730: f32 = 0.0;
    let mut t731: f32 = 0.0;
    let mut t732: f32 = 0.0;
    let mut t733: f32 = 0.0;
    let mut t734: f32 = 0.0;
    let mut t735: f32 = 0.0;
    let mut t736: f32 = 0.0;
    let mut t737: f32 = 0.0;
    let mut t738: f32 = 0.0;
    let mut t739: f32 = 0.0;
    let mut t740: f32 = 0.0;
    let mut t741: f32 = 0.0;
    let mut t742: f32 = 0.0;
    let mut t743: f32 = 0.0;
    let mut t744: f32 = 0.0;
    let mut t745: f32 = 0.0;
    let mut t746: f32 = 0.0;
    let mut t747: f32 = 0.0;
    let mut t748: f32 = 0.0;
    let mut t749: f32 = 0.0;
    let mut t750: f32 = 0.0;
    let mut t751: f32 = 0.0;
    let mut t752: f32 = 0.0;
    let mut t753: f32 = 0.0;
    let mut t754: f32 = 0.0;
    let mut t755: f32 = 0.0;
    let mut t756: f32 = 0.0;
    let mut t757: f32 = 0.0;
    let mut t758: f32 = 0.0;
    let mut t759: f32 = 0.0;
    let mut t760: f32 = 0.0;
    let mut t761: f32 = 0.0;
    let mut t762: f32 = 0.0;
    let mut t763: bool = false;
    let mut t926: bool = false;
    let mut t935: f32 = 0.0;
    let mut t936: f32 = 0.0;
    let mut t937: f32 = 0.0;
    let mut t938: f32 = 0.0;
    let mut t939: f32 = 0.0;
    let mut t940: f32 = 0.0;
    let mut t941: f32 = 0.0;
    let mut t942: f32 = 0.0;
    let mut t943: f32 = 0.0;
    let mut t944: f32 = 0.0;
    let mut t945: f32 = 0.0;
    let mut t946: f32 = 0.0;
    let mut t947: f32 = 0.0;
    let mut t948: bool = false;
    let mut t981: bool = false;
    let mut t1051: f32 = 0.0;
    let mut t1052: f32 = 0.0;
    let mut t1053: f32 = 0.0;
    let mut t1054: f32 = 0.0;
    let mut t1055: f32 = 0.0;
    let mut t1056: f32 = 0.0;
    let mut t1057: f32 = 0.0;
    let mut t1058: f32 = 0.0;
    let mut t1059: f32 = 0.0;
    let mut t1060: f32 = 0.0;
    let mut t1061: f32 = 0.0;
    let mut t1062: f32 = 0.0;
    let mut t1063: f32 = 0.0;
    let mut t1064: f32 = 0.0;
    let mut t1065: f32 = 0.0;
    let mut t1066: f32 = 0.0;
    let mut t1067: f32 = 0.0;
    let mut t1068: f32 = 0.0;
    let mut t1069: f32 = 0.0;
    let mut t1070: f32 = 0.0;
    let mut t1071: f32 = 0.0;
    let mut t1072: f32 = 0.0;
    let mut t1073: f32 = 0.0;
    let mut t1074: f32 = 0.0;
    let mut t1075: f32 = 0.0;
    let mut t1076: f32 = 0.0;
    let mut t1077: f32 = 0.0;
    let mut t1078: f32 = 0.0;
    let mut t1079: f32 = 0.0;
    let mut t1080: f32 = 0.0;
    let mut t1081: f32 = 0.0;
    let mut t1082: f32 = 0.0;
    let mut t1083: f32 = 0.0;
    let mut t1084: f32 = 0.0;
    let mut t1085: f32 = 0.0;
    let mut t1086: f32 = 0.0;
    let mut t1087: f32 = 0.0;
    let mut t1088: f32 = 0.0;
    let mut t1089: f32 = 0.0;
    let mut t1090: f32 = 0.0;
    let mut t1091: f32 = 0.0;
    let mut t1092: f32 = 0.0;
    let mut t1093: f32 = 0.0;
    let mut t1094: f32 = 0.0;
    let mut t1095: f32 = 0.0;
    let mut t1096: f32 = 0.0;
    let mut t1097: f32 = 0.0;
    let mut t1098: f32 = 0.0;
    let mut t1099: f32 = 0.0;
    let mut t1100: f32 = 0.0;
    let mut t1101: f32 = 0.0;
    let mut t1102: f32 = 0.0;
    let mut t1103: f32 = 0.0;
    let mut t1104: f32 = 0.0;
    let mut t1105: f32 = 0.0;
    let mut t1106: f32 = 0.0;
    let mut t1107: f32 = 0.0;
    let mut t1108: f32 = 0.0;
    let mut t1109: f32 = 0.0;
    let mut t1110: f32 = 0.0;
    let mut t1111: f32 = 0.0;
    let mut t1112: f32 = 0.0;
    let mut t1113: f32 = 0.0;
    let mut t1114: f32 = 0.0;
    let mut t1115: f32 = 0.0;
    let mut t1116: f32 = 0.0;
    let mut t1117: f32 = 0.0;
    let mut t1118: f32 = 0.0;
    let mut t1119: f32 = 0.0;
    let mut t1120: f32 = 0.0;
    let mut t1121: f32 = 0.0;
    let mut t1122: f32 = 0.0;
    let mut t1123: f32 = 0.0;
    let mut t1124: f32 = 0.0;
    let mut t1125: f32 = 0.0;
    let mut t1126: f32 = 0.0;
    let mut t1127: f32 = 0.0;
    let mut t1128: f32 = 0.0;
    let mut t1129: f32 = 0.0;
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
    let mut t764: bool = false;
    let mut t927: bool = false;
    let mut t949: bool = false;
    let mut t982: bool = false;
    let mut t995: f32 = 0.0;
    let mut t996: f32 = 0.0;
    let mut t997: f32 = 0.0;
    let mut t998: f32 = 0.0;
    let mut t999: f32 = 0.0;
    let mut t1000: f32 = 0.0;
    let mut t1001: f32 = 0.0;
    let mut t1002: f32 = 0.0;
    let mut t1003: f32 = 0.0;
    let mut t1004: f32 = 0.0;
    let mut t1005: f32 = 0.0;
    let mut t1006: f32 = 0.0;
    let mut t1007: f32 = 0.0;
    let mut t1008: f32 = 0.0;
    let mut t1009: f32 = 0.0;
    let mut t1010: f32 = 0.0;
    let mut t1011: f32 = 0.0;
    let mut t1012: f32 = 0.0;
    let mut t1013: f32 = 0.0;
    let mut t1014: f32 = 0.0;
    let mut t1015: f32 = 0.0;
    let mut t1016: f32 = 0.0;
    let mut t1017: f32 = 0.0;
    let mut t1018: f32 = 0.0;
    let mut t1019: f32 = 0.0;
    let mut t1020: f32 = 0.0;
    let mut t1021: f32 = 0.0;
    let mut t1022: f32 = 0.0;
    let mut t1023: f32 = 0.0;
    let mut t1024: f32 = 0.0;
    let mut t1025: f32 = 0.0;
    let mut t1026: f32 = 0.0;
    let mut t1027: f32 = 0.0;
    let mut t1028: f32 = 0.0;
    let mut t1029: f32 = 0.0;
    let mut t1030: f32 = 0.0;
    let mut t1031: f32 = 0.0;
    let mut t1032: f32 = 0.0;
    let mut t1033: f32 = 0.0;
    let mut t1034: f32 = 0.0;
    let mut t1035: f32 = 0.0;
    let mut t1036: f32 = 0.0;
    let mut t1037: f32 = 0.0;
    let mut t1038: f32 = 0.0;
    let mut t1039: f32 = 0.0;
    let mut t1040: f32 = 0.0;
    let mut t1041: f32 = 0.0;
    let mut t1042: f32 = 0.0;
    let mut t1043: f32 = 0.0;
    let mut t1044: f32 = 0.0;
    let mut t1045: f32 = 0.0;
    let mut t765: bool = false;
    let mut t844: f32 = 0.0;
    let mut t845: f32 = 0.0;
    let mut t846: f32 = 0.0;
    let mut t847: f32 = 0.0;
    let mut t848: f32 = 0.0;
    let mut t849: f32 = 0.0;
    let mut t850: f32 = 0.0;
    let mut t851: f32 = 0.0;
    let mut t852: f32 = 0.0;
    let mut t853: bool = false;
    let mut t868: f32 = 0.0;
    let mut t869: f32 = 0.0;
    let mut t870: f32 = 0.0;
    let mut t871: f32 = 0.0;
    let mut t872: f32 = 0.0;
    let mut t873: f32 = 0.0;
    let mut t874: f32 = 0.0;
    let mut t875: f32 = 0.0;
    let mut t876: f32 = 0.0;
    let mut t877: f32 = 0.0;
    let mut t878: f32 = 0.0;
    let mut t879: f32 = 0.0;
    let mut t880: f32 = 0.0;
    let mut t881: f32 = 0.0;
    let mut t882: f32 = 0.0;
    let mut t883: f32 = 0.0;
    let mut t884: f32 = 0.0;
    let mut t885: f32 = 0.0;
    let mut t886: f32 = 0.0;
    let mut t887: f32 = 0.0;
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
    let mut t911: bool = false;
    let mut t928: f32 = 0.0;
    let mut t929: f32 = 0.0;
    let mut t930: f32 = 0.0;
    let mut t931: f32 = 0.0;
    let mut t932: f32 = 0.0;
    let mut t933: f32 = 0.0;
    let mut t934: f32 = 0.0;
    let mut t950: f32 = 0.0;
    let mut t951: f32 = 0.0;
    let mut t952: f32 = 0.0;
    let mut t953: f32 = 0.0;
    let mut t954: f32 = 0.0;
    let mut t955: f32 = 0.0;
    let mut t956: f32 = 0.0;
    let mut t957: f32 = 0.0;
    let mut t958: f32 = 0.0;
    let mut t959: f32 = 0.0;
    let mut t960: f32 = 0.0;
    let mut t961: f32 = 0.0;
    let mut t962: f32 = 0.0;
    let mut t963: f32 = 0.0;
    let mut t964: f32 = 0.0;
    let mut t965: f32 = 0.0;
    let mut t966: f32 = 0.0;
    let mut t967: f32 = 0.0;
    let mut t968: f32 = 0.0;
    let mut t969: f32 = 0.0;
    let mut t970: f32 = 0.0;
    let mut t971: f32 = 0.0;
    let mut t972: f32 = 0.0;
    let mut t983: bool = false;
    let mut t766: f32 = 0.0;
    let mut t767: f32 = 0.0;
    let mut t768: f32 = 0.0;
    let mut t769: f32 = 0.0;
    let mut t770: f32 = 0.0;
    let mut t771: f32 = 0.0;
    let mut t772: f32 = 0.0;
    let mut t773: f32 = 0.0;
    let mut t774: f32 = 0.0;
    let mut t775: bool = false;
    let mut t790: f32 = 0.0;
    let mut t791: f32 = 0.0;
    let mut t792: f32 = 0.0;
    let mut t793: f32 = 0.0;
    let mut t794: f32 = 0.0;
    let mut t795: f32 = 0.0;
    let mut t796: f32 = 0.0;
    let mut t797: f32 = 0.0;
    let mut t798: f32 = 0.0;
    let mut t799: f32 = 0.0;
    let mut t800: f32 = 0.0;
    let mut t801: f32 = 0.0;
    let mut t802: f32 = 0.0;
    let mut t803: f32 = 0.0;
    let mut t804: f32 = 0.0;
    let mut t805: f32 = 0.0;
    let mut t806: f32 = 0.0;
    let mut t807: f32 = 0.0;
    let mut t808: f32 = 0.0;
    let mut t809: f32 = 0.0;
    let mut t810: f32 = 0.0;
    let mut t811: f32 = 0.0;
    let mut t812: f32 = 0.0;
    let mut t813: f32 = 0.0;
    let mut t814: f32 = 0.0;
    let mut t815: f32 = 0.0;
    let mut t816: f32 = 0.0;
    let mut t817: f32 = 0.0;
    let mut t818: f32 = 0.0;
    let mut t819: f32 = 0.0;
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
    let mut t833: bool = false;
    let mut t854: bool = false;
    let mut t984: f32 = 0.0;
    let mut t985: f32 = 0.0;
    let mut t986: f32 = 0.0;
    let mut t776: bool = false;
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
    let mut t777: f32 = 0.0;
    let mut t778: f32 = 0.0;
    let mut t779: f32 = 0.0;
    let mut t780: f32 = 0.0;
    let mut t781: f32 = 0.0;
    let mut t782: f32 = 0.0;
    let mut t783: f32 = 0.0;
    let mut t784: f32 = 0.0;
    let mut t785: f32 = 0.0;
    let mut t786: f32 = 0.0;
    let mut t787: f32 = 0.0;
    let mut t788: f32 = 0.0;
    let mut t789: f32 = 0.0;
    t710 = (v.state.vec(0x58)[0] - origin[0]);
    t711 = (v.state.vec(0x58)[1] - origin[1]);
    t712 = (v.state.vec(0x58)[2] - origin[2]);
    t716 = (t710 * t710);
    t717 = (t712 * t712);
    t718 = (t716 + t717);
    t719 = v.param(24);
    t720 = (t719 + 6.5_f32);
    t721 = (t720 * t720);
    t722 = !(t721 > t718);
    if t722 {
    } else {
        scratch[0] = axis[0];
        scratch[1] = axis[1];
        scratch[2] = axis[2];
        t723 = (axis[2] * 0.0_f32);
        t724 = (axis[1] * 0.0_f32);
        t725 = (axis[0] * 0.0_f32);
        t726 = (t724 - axis[0]);
        t727 = (t725 - t723);
        t728 = (axis[2] - t724);
        t729 = (t726 * t726);
        t730 = (t728 * t728);
        t731 = (t727 * t727);
        t732 = (t730 + t731);
        t733 = (t732 + t729);
        t734 = sqrt(t733);
        t735 = (t734 + 0.0010000000474974513_f32);
        t736 = (t727 / t735);
        t737 = (t728 / t735);
        t738 = (t726 / t735);
        t739 = (t736 * axis[0]);
        t740 = (t737 * axis[1]);
        t741 = (t739 - t740);
        t742 = (t737 * axis[2]);
        t743 = (t738 * axis[0]);
        t744 = (t738 * axis[1]);
        t745 = (t742 - t743);
        t746 = (t736 * axis[2]);
        t747 = (t744 - t746);
        t748 = (t711 * t736);
        t749 = (t710 * t737);
        t750 = (t748 + t749);
        t751 = (t712 * t738);
        t752 = (t750 + t751);
        t753 = (t710 * t747);
        t754 = (t710 * axis[0]);
        t755 = (t711 * axis[1]);
        t756 = (t754 + t755);
        t757 = (t712 * axis[2]);
        t758 = (t756 + t757);
        t759 = (t711 * t745);
        t760 = (t753 + t759);
        t761 = (t712 * t741);
        t762 = (t760 + t761);
        t763 = (-4.0_f32 > t758);
        if t763 {
        } else {
            t764 = !(-1.0_f32 > t758);
            if t764 {
                t765 = !(2.0_f32 > t758);
                if t765 {
                } else {
                    t766 = (axis[1] * 0.5547000169754028_f32);
                    t767 = (axis[0] * 0.5547000169754028_f32);
                    t768 = (axis[2] * 0.5547000169754028_f32);
                    t769 = (t747 * 0.8320500254631042_f32);
                    t770 = (t745 * 0.8320500254631042_f32);
                    t771 = (t741 * 0.8320500254631042_f32);
                    t772 = (t769 + t767);
                    t773 = (t770 + t766);
                    t774 = (t771 + t768);
                    t775 = !(5.0_f32 > t752);
                    if t775 {
                    } else {
                        t776 = !(t752 > -5.0_f32);
                        if t776 {
                        } else {
                            t777 = (t747 * 5.0_f32);
                            t778 = (t777 + origin[0]);
                            t779 = (t745 * 5.0_f32);
                            t780 = (t741 * 5.0_f32);
                            t781 = (t778 - axis[0]);
                            t782 = (origin[1] + t779);
                            t783 = (origin[2] + t780);
                            t784 = (t781 - t772);
                            t785 = (t782 - axis[1]);
                            t786 = (t783 - axis[2]);
                            t787 = (t785 - t773);
                            t788 = (t786 - t774);
                            t789 = v.param(104);
                            geometry_contact(
                                v,
                                w,
                                "plane",
                                [t784, t787, t788],
                                Some([t772, t773, t774]),
                                Response {
                                    thickness: 1.0_f32,
                                    friction: t789,
                                    bounce: 0.30000001192092896_f32,
                                    correction: 0.029999999329447746_f32,
                                },
                                0,
                            );
                        }
                    }
                    t790 = (axis[1] * 3.0_f32);
                    t791 = (axis[0] * 3.0_f32);
                    t792 = (t747 * 2.0_f32);
                    t793 = (t745 * 2.0_f32);
                    t794 = (t741 * 2.0_f32);
                    t795 = (axis[2] * 3.0_f32);
                    t796 = (t791 - t792);
                    t797 = (t790 - t793);
                    t798 = (t795 - t794);
                    t799 = (t747 * 5.0_f32);
                    t800 = (t745 * 5.0_f32);
                    t801 = (t741 * 5.0_f32);
                    t802 = (t737 * 5.0_f32);
                    t803 = (t736 * 5.0_f32);
                    t804 = (t738 * 5.0_f32);
                    t805 = (origin[1] + t800);
                    t806 = (t799 + origin[0]);
                    t807 = (origin[2] + t801);
                    t808 = (t805 + t803);
                    t809 = (t806 + t802);
                    t810 = (t807 + t804);
                    t811 = (t808 - axis[1]);
                    t812 = (t809 - axis[0]);
                    t813 = (t810 - axis[2]);
                    t814 = v.param(104);
                    geometry_contact(
                        v,
                        w,
                        "line",
                        [t812, t811, t813],
                        Some([t796, t797, t798]),
                        Response {
                            thickness: 0.0_f32,
                            friction: t814,
                            bounce: 0.30000001192092896_f32,
                            correction: 0.029999999329447746_f32,
                        },
                        0,
                    );
                    t815 = (t791 - t792);
                    t816 = (t790 - t793);
                    t817 = (t795 - t794);
                    t818 = (t799 + origin[0]);
                    t819 = (origin[1] + t800);
                    t820 = (origin[2] + t801);
                    t821 = (t818 - t802);
                    t822 = (t819 - t803);
                    t823 = (t820 - t804);
                    t824 = (t821 - axis[0]);
                    t825 = (t822 - axis[1]);
                    t826 = (t823 - axis[2]);
                    t827 = v.param(104);
                    geometry_contact(
                        v,
                        w,
                        "line",
                        [t824, t825, t826],
                        Some([t815, t816, t817]),
                        Response {
                            thickness: 0.0_f32,
                            friction: t827,
                            bounce: 0.30000001192092896_f32,
                            correction: 0.029999999329447746_f32,
                        },
                        0,
                    );
                    t828 = (t762 - 5.0_f32);
                    t829 = (t758 + 1.0_f32);
                    t830 = (t828 * 3.0_f32);
                    t831 = (t829 * 2.0_f32);
                    t832 = (t830 + t831);
                    t833 = !(0.0_f32 > t832);
                    if t833 {
                    } else {
                        geometry_contact(
                            v,
                            w,
                            "plane",
                            [origin[0], origin[1], origin[2]],
                            Some([t737, t736, t738]),
                            Response {
                                thickness: 5.0_f32,
                                friction: 1.0_f32,
                                bounce: 1.5_f32,
                                correction: 1.0_f32,
                            },
                            0,
                        );
                    }
                }
            } else {
                t844 = (axis[1] * 0.5547000169754028_f32);
                t845 = (axis[0] * 0.5547000169754028_f32);
                t846 = (axis[2] * 0.5547000169754028_f32);
                t847 = (t747 * 0.8320500254631042_f32);
                t848 = (t745 * 0.8320500254631042_f32);
                t849 = (t741 * 0.8320500254631042_f32);
                t850 = (t847 - t845);
                t851 = (t848 - t844);
                t852 = (t849 - t846);
                t853 = !(5.0_f32 > t752);
                if t853 {
                } else {
                    t854 = !(t752 > -5.0_f32);
                    if t854 {
                    } else {
                        t855 = (t747 * 5.0_f32);
                        t856 = (t855 + origin[0]);
                        t857 = (t745 * 5.0_f32);
                        t858 = (t741 * 5.0_f32);
                        t859 = (t856 - axis[0]);
                        t860 = (origin[1] + t857);
                        t861 = (origin[2] + t858);
                        t862 = (t859 - t850);
                        t863 = (t860 - axis[1]);
                        t864 = (t861 - axis[2]);
                        t865 = (t863 - t851);
                        t866 = (t864 - t852);
                        t867 = v.param(104);
                        geometry_contact(
                            v,
                            w,
                            "plane",
                            [t862, t865, t866],
                            Some([t850, t851, t852]),
                            Response {
                                thickness: 1.0_f32,
                                friction: t867,
                                bounce: 0.30000001192092896_f32,
                                correction: 0.029999999329447746_f32,
                            },
                            0,
                        );
                    }
                }
                t868 = (axis[1] * 3.0_f32);
                t869 = (axis[0] * 3.0_f32);
                t870 = (t747 * 2.0_f32);
                t871 = (t745 * 2.0_f32);
                t872 = (t741 * 2.0_f32);
                t873 = (axis[2] * 3.0_f32);
                t874 = (t869 + t870);
                t875 = (t868 + t871);
                t876 = (t873 + t872);
                t877 = (t747 * 5.0_f32);
                t878 = (t745 * 5.0_f32);
                t879 = (t741 * 5.0_f32);
                t880 = (t737 * 5.0_f32);
                t881 = (t736 * 5.0_f32);
                t882 = (t738 * 5.0_f32);
                t883 = (origin[1] + t878);
                t884 = (t877 + origin[0]);
                t885 = (origin[2] + t879);
                t886 = (t883 + t881);
                t887 = (t884 + t880);
                t888 = (t885 + t882);
                t889 = (t886 - axis[1]);
                t890 = (t887 - axis[0]);
                t891 = (t888 - axis[2]);
                t892 = v.param(104);
                geometry_contact(
                    v,
                    w,
                    "line",
                    [t890, t889, t891],
                    Some([t874, t875, t876]),
                    Response {
                        thickness: 0.0_f32,
                        friction: t892,
                        bounce: 0.30000001192092896_f32,
                        correction: 0.029999999329447746_f32,
                    },
                    0,
                );
                t893 = (t869 + t870);
                t894 = (t868 + t871);
                t895 = (t873 + t872);
                t896 = (t877 + origin[0]);
                t897 = (origin[1] + t878);
                t898 = (origin[2] + t879);
                t899 = (t896 - t880);
                t900 = (t897 - t881);
                t901 = (t898 - t882);
                t902 = (t899 - axis[0]);
                t903 = (t900 - axis[1]);
                t904 = (t901 - axis[2]);
                t905 = v.param(104);
                geometry_contact(
                    v,
                    w,
                    "line",
                    [t902, t903, t904],
                    Some([t893, t894, t895]),
                    Response {
                        thickness: 0.0_f32,
                        friction: t905,
                        bounce: 0.30000001192092896_f32,
                        correction: 0.029999999329447746_f32,
                    },
                    0,
                );
                t906 = (t762 - 5.0_f32);
                t907 = (t758 + 1.0_f32);
                t908 = (t906 * 3.0_f32);
                t909 = (t907 * 2.0_f32);
                t910 = (t908 - t909);
                t911 = !(0.0_f32 > t910);
                if t911 {
                } else {
                    geometry_contact(
                        v,
                        w,
                        "plane",
                        [origin[0], origin[1], origin[2]],
                        Some([t737, t736, t738]),
                        Response {
                            thickness: 5.0_f32,
                            friction: 1.0_f32,
                            bounce: 1.5_f32,
                            correction: 1.0_f32,
                        },
                        0,
                    );
                }
            }
        }
        t926 = !(2.5_f32 > t758);
        if t926 {
        } else {
            t927 = !(t758 > -1.0_f32);
            if t927 {
            } else {
                t928 = (t745 * 2.5_f32);
                t929 = (t747 * 2.5_f32);
                t930 = (t741 * 2.5_f32);
                t931 = (t929 + origin[0]);
                t932 = (origin[1] + t928);
                t933 = (origin[2] + t930);
                t934 = v.param(104);
                geometry_contact(
                    v,
                    w,
                    "line",
                    [t931, t932, t933],
                    Some([axis[0], axis[1], axis[2]]),
                    Response {
                        thickness: 1.5_f32,
                        friction: t934,
                        bounce: 0.30000001192092896_f32,
                        correction: 0.029999999329447746_f32,
                    },
                    0,
                );
            }
        }
        t935 = (axis[1] * 2.5_f32);
        t936 = (axis[0] * 2.5_f32);
        t937 = (t747 * 2.5_f32);
        t938 = (t936 + origin[0]);
        t939 = (t741 * 2.5_f32);
        t940 = (axis[2] * 2.5_f32);
        t941 = (t745 * 2.5_f32);
        t942 = (t938 + t937);
        t943 = (origin[1] + t935);
        t944 = (origin[2] + t940);
        t945 = (t943 + t941);
        t946 = (t944 + t939);
        t947 = v.param(104);
        geometry_contact(
            v,
            w,
            "point",
            [t942, t945, t946],
            None,
            Response {
                thickness: 1.5_f32,
                friction: t947,
                bounce: 0.30000001192092896_f32,
                correction: 0.029999999329447746_f32,
            },
            0,
        );
        t948 = !(5.0_f32 > t752);
        if t948 {
        } else {
            t949 = !(t752 > -5.0_f32);
            if t949 {
            } else {
                t950 = (t747 * 3.0_f32);
                t951 = (axis[0] * 4.0_f32);
                t952 = (axis[1] * 4.0_f32);
                t953 = (axis[2] * 4.0_f32);
                t954 = (t745 * 3.0_f32);
                t955 = (t741 * 3.0_f32);
                t956 = (t950 + origin[0]);
                t957 = (origin[1] + t954);
                t958 = (origin[2] + t955);
                t959 = (t956 - t951);
                t960 = (t957 - t952);
                t961 = (t958 - t953);
                t962 = v.param(104);
                geometry_contact(
                    v,
                    w,
                    "line",
                    [t959, t960, t961],
                    Some([t737, t736, t738]),
                    Response {
                        thickness: 0.0_f32,
                        friction: t962,
                        bounce: 0.30000001192092896_f32,
                        correction: 0.029999999329447746_f32,
                    },
                    0,
                );
                t963 = (t950 + origin[0]);
                t964 = (origin[1] + t954);
                t965 = (axis[0] * 2.0_f32);
                t966 = (axis[1] * 2.0_f32);
                t967 = (axis[2] * 2.0_f32);
                t968 = (t963 + t965);
                t969 = (t964 + t966);
                t970 = (origin[2] + t955);
                t971 = (t970 + t967);
                t972 = v.param(104);
                geometry_contact(
                    v,
                    w,
                    "line",
                    [t968, t969, t971],
                    Some([t737, t736, t738]),
                    Response {
                        thickness: 0.0_f32,
                        friction: t972,
                        bounce: 0.30000001192092896_f32,
                        correction: 0.029999999329447746_f32,
                    },
                    0,
                );
            }
        }
        t981 = !(3.0_f32 > t762);
        if t981 {
        } else {
            t982 = !(5.0_f32 > t752);
            if t982 {
            } else {
                t983 = !(t752 > -5.0_f32);
                if t983 {
                } else {
                    t984 = (origin[0] - axis[0]);
                    t985 = (origin[1] - axis[1]);
                    t986 = (origin[2] - axis[2]);
                    geometry_contact(
                        v,
                        w,
                        "plane",
                        [t984, t985, t986],
                        Some([axis[0], axis[1], axis[2]]),
                        Response {
                            thickness: 3.0_f32,
                            friction: 1.0_f32,
                            bounce: 1.5_f32,
                            correction: 1.0_f32,
                        },
                        0,
                    );
                }
            }
            t995 = (axis[0] * 4.0_f32);
            t996 = (axis[1] * 4.0_f32);
            t997 = (axis[2] * 4.0_f32);
            t998 = (t737 * 5.0_f32);
            t999 = (t736 * 5.0_f32);
            t1000 = (t998 + origin[0]);
            t1001 = (origin[1] + t999);
            t1002 = (t738 * 5.0_f32);
            t1003 = (origin[2] + t1002);
            t1004 = (t1000 - t995);
            t1005 = (t1001 - t996);
            t1006 = (t1003 - t997);
            geometry_contact(
                v,
                w,
                "line",
                [t1004, t1005, t1006],
                Some([t747, t745, t741]),
                Response {
                    thickness: 0.0_f32,
                    friction: 1.0_f32,
                    bounce: 1.5_f32,
                    correction: 1.0_f32,
                },
                0,
            );
            t1007 = (origin[0] - t998);
            t1008 = (origin[1] - t999);
            t1009 = (origin[2] - t1002);
            t1010 = (t1007 - t995);
            t1011 = (t1008 - t996);
            t1012 = (t1009 - t997);
            geometry_contact(
                v,
                w,
                "line",
                [t1010, t1011, t1012],
                Some([t747, t745, t741]),
                Response {
                    thickness: 0.0_f32,
                    friction: 1.0_f32,
                    bounce: 1.5_f32,
                    correction: 1.0_f32,
                },
                0,
            );
            t1013 = (t998 + origin[0]);
            t1014 = (origin[1] + t999);
            t1015 = (axis[0] * 2.0_f32);
            t1016 = (axis[1] * 2.0_f32);
            t1017 = (axis[2] * 2.0_f32);
            t1018 = (t1013 + t1015);
            t1019 = (t1014 + t1016);
            t1020 = (origin[2] + t1002);
            t1021 = (t1020 + t1017);
            geometry_contact(
                v,
                w,
                "line",
                [t1018, t1019, t1021],
                Some([t747, t745, t741]),
                Response {
                    thickness: 0.0_f32,
                    friction: 1.0_f32,
                    bounce: 1.5_f32,
                    correction: 1.0_f32,
                },
                0,
            );
            t1022 = (origin[0] - t998);
            t1023 = (origin[1] - t999);
            t1024 = (origin[2] - t1002);
            t1025 = (t1022 + t1015);
            t1026 = (t1023 + t1016);
            t1027 = (t1024 + t1017);
            geometry_contact(
                v,
                w,
                "line",
                [t1025, t1026, t1027],
                Some([t747, t745, t741]),
                Response {
                    thickness: 0.0_f32,
                    friction: 1.0_f32,
                    bounce: 1.5_f32,
                    correction: 1.0_f32,
                },
                0,
            );
            t1028 = (axis[0] * 3.799999952316284_f32);
            t1029 = (axis[1] * 3.799999952316284_f32);
            t1030 = (axis[2] * 3.799999952316284_f32);
            t1031 = (t737 * 1.2999999523162842_f32);
            t1032 = (t736 * 1.2999999523162842_f32);
            t1033 = (t738 * 1.2999999523162842_f32);
            t1034 = (t1031 + origin[0]);
            t1035 = (origin[1] + t1032);
            t1036 = (origin[2] + t1033);
            t1037 = (t1034 + t1028);
            t1038 = (t1035 + t1029);
            t1039 = (t1036 + t1030);
            geometry_contact(
                v,
                w,
                "line",
                [t1037, t1038, t1039],
                Some([t747, t745, t741]),
                Response {
                    thickness: 0.20000000298023224_f32,
                    friction: 1.0_f32,
                    bounce: 1.5_f32,
                    correction: 1.0_f32,
                },
                0,
            );
            t1040 = (origin[0] - t1031);
            t1041 = (origin[1] - t1032);
            t1042 = (origin[2] - t1033);
            t1043 = (t1040 + t1028);
            t1044 = (t1041 + t1029);
            t1045 = (t1042 + t1030);
            geometry_contact(
                v,
                w,
                "line",
                [t1043, t1044, t1045],
                Some([t747, t745, t741]),
                Response {
                    thickness: 0.20000000298023224_f32,
                    friction: 1.0_f32,
                    bounce: 1.5_f32,
                    correction: 1.0_f32,
                },
                0,
            );
        }
        t1051 = (axis[0] * 4.0_f32);
        t1052 = (axis[1] * 4.0_f32);
        t1053 = (axis[2] * 4.0_f32);
        t1054 = (t736 * 5.0_f32);
        t1055 = (t737 * 5.0_f32);
        t1056 = (t738 * 5.0_f32);
        t1057 = (t747 * 3.0_f32);
        t1058 = (t745 * 3.0_f32);
        t1059 = (t741 * 3.0_f32);
        t1060 = (t1057 + origin[0]);
        t1061 = (origin[1] + t1058);
        t1062 = (origin[2] + t1059);
        t1063 = (t1060 + t1055);
        t1064 = (t1061 + t1054);
        t1065 = (t1062 + t1056);
        t1066 = (t1063 - t1051);
        t1067 = (t1064 - t1052);
        t1068 = (t1065 - t1053);
        t1069 = v.param(104);
        geometry_contact(
            v,
            w,
            "point",
            [t1066, t1067, t1068],
            None,
            Response {
                thickness: 0.0_f32,
                friction: t1069,
                bounce: 0.30000001192092896_f32,
                correction: 0.029999999329447746_f32,
            },
            0,
        );
        t1070 = (origin[0] + t1057);
        t1071 = (origin[1] + t1058);
        t1072 = (origin[2] + t1059);
        t1073 = (t1070 - t1055);
        t1074 = (t1071 - t1054);
        t1075 = (t1072 - t1056);
        t1076 = (t1073 - t1051);
        t1077 = (t1074 - t1052);
        t1078 = (t1075 - t1053);
        t1079 = v.param(104);
        geometry_contact(
            v,
            w,
            "point",
            [t1076, t1077, t1078],
            None,
            Response {
                thickness: 0.0_f32,
                friction: t1079,
                bounce: 0.30000001192092896_f32,
                correction: 0.029999999329447746_f32,
            },
            0,
        );
        t1080 = (origin[0] + t1057);
        t1081 = (origin[1] + t1058);
        t1082 = (axis[0] * 2.0_f32);
        t1083 = (axis[1] * 2.0_f32);
        t1084 = (t1080 + t1055);
        t1085 = (t1081 + t1054);
        t1086 = (axis[2] * 2.0_f32);
        t1087 = (origin[2] + t1059);
        t1088 = (t1084 + t1082);
        t1089 = (t1085 + t1083);
        t1090 = (t1087 + t1056);
        t1091 = (t1090 + t1086);
        t1092 = v.param(104);
        geometry_contact(
            v,
            w,
            "point",
            [t1088, t1089, t1091],
            None,
            Response {
                thickness: 0.0_f32,
                friction: t1092,
                bounce: 0.30000001192092896_f32,
                correction: 0.029999999329447746_f32,
            },
            0,
        );
        t1093 = (t1057 + origin[0]);
        t1094 = (origin[1] + t1058);
        t1095 = (origin[2] + t1059);
        t1096 = (t1093 - t1055);
        t1097 = (t1094 - t1054);
        t1098 = (t1095 - t1056);
        t1099 = (t1096 + t1082);
        t1100 = (t1097 + t1083);
        t1101 = (t1098 + t1086);
        t1102 = v.param(104);
        geometry_contact(
            v,
            w,
            "point",
            [t1099, t1100, t1101],
            None,
            Response {
                thickness: 0.0_f32,
                friction: t1102,
                bounce: 0.30000001192092896_f32,
                correction: 0.029999999329447746_f32,
            },
            0,
        );
        t1103 = (t747 * 5.0_f32);
        t1104 = (t741 * 5.0_f32);
        t1105 = (origin[0] + t1103);
        t1106 = (t745 * 5.0_f32);
        t1107 = (origin[1] + t1106);
        t1108 = (t1105 + t1055);
        t1109 = (origin[2] + t1104);
        t1110 = (t1107 + t1054);
        t1111 = (t1108 - axis[0]);
        t1112 = (t1109 + t1056);
        t1113 = (t1110 - axis[1]);
        t1114 = (t1112 - axis[2]);
        t1115 = v.param(104);
        geometry_contact(
            v,
            w,
            "point",
            [t1111, t1113, t1114],
            None,
            Response {
                thickness: 0.0_f32,
                friction: t1115,
                bounce: 0.30000001192092896_f32,
                correction: 0.029999999329447746_f32,
            },
            0,
        );
        t1116 = (origin[0] + t1103);
        t1117 = (origin[1] + t1106);
        t1118 = (origin[2] + t1104);
        t1119 = (t1116 - t1055);
        t1120 = (t1117 - t1054);
        t1121 = (t1118 - t1056);
        t1122 = (t1119 - axis[0]);
        t1123 = (t1120 - axis[1]);
        t1124 = (t1121 - axis[2]);
        t1125 = v.param(104);
        geometry_contact(
            v,
            w,
            "point",
            [t1122, t1123, t1124],
            None,
            Response {
                thickness: 0.0_f32,
                friction: t1125,
                bounce: 0.30000001192092896_f32,
                correction: 0.029999999329447746_f32,
            },
            0,
        );
        t1126 = (axis[0] * 3.799999952316284_f32);
        t1127 = (axis[1] * 3.799999952316284_f32);
        t1128 = (axis[2] * 3.799999952316284_f32);
        t1129 = (t737 * 1.2999999523162842_f32);
        t1130 = (t736 * 1.2999999523162842_f32);
        t1131 = (t738 * 1.2999999523162842_f32);
        t1132 = (t747 * 3.0_f32);
        t1133 = (t745 * 3.0_f32);
        t1134 = (t741 * 3.0_f32);
        t1135 = (t1132 + origin[0]);
        t1136 = (t1133 + origin[1]);
        t1137 = (t1134 + origin[2]);
        t1138 = (t1129 + t1135);
        t1139 = (t1130 + t1136);
        t1140 = (t1131 + t1137);
        t1141 = (t1126 + t1138);
        t1142 = (t1127 + t1139);
        t1143 = (t1128 + t1140);
        geometry_contact(
            v,
            w,
            "point",
            [t1141, t1142, t1143],
            None,
            Response {
                thickness: 0.20000000298023224_f32,
                friction: 1.0_f32,
                bounce: 1.5_f32,
                correction: 1.0_f32,
            },
            0,
        );
        t1144 = (axis[0] * 3.799999952316284_f32);
        t1145 = (axis[1] * 3.799999952316284_f32);
        t1146 = (axis[2] * 3.799999952316284_f32);
        t1147 = (t737 * 1.2999999523162842_f32);
        t1148 = (t736 * 1.2999999523162842_f32);
        t1149 = (t738 * 1.2999999523162842_f32);
        t1150 = (t747 * 3.0_f32);
        t1151 = (t745 * 3.0_f32);
        t1152 = (t741 * 3.0_f32);
        t1153 = (t1150 + origin[0]);
        t1154 = (t1151 + origin[1]);
        t1155 = (t1152 + origin[2]);
        t1156 = (t1153 - t1147);
        t1157 = (t1154 - t1148);
        t1158 = (t1155 - t1149);
        t1159 = (t1144 + t1156);
        t1160 = (t1145 + t1157);
        t1161 = (t1146 + t1158);
        geometry_contact(
            v,
            w,
            "point",
            [t1159, t1160, t1161],
            None,
            Response {
                thickness: 0.20000000298023224_f32,
                friction: 1.0_f32,
                bounce: 1.5_f32,
                correction: 1.0_f32,
            },
            0,
        );
    }
    return;
}
fn kind_13(v: &mut Vehicle, w: &mut World, origin: V3, axis: V3, scratch: &mut V3) {
    let mut t1162: f32 = 0.0;
    let mut t1163: f32 = 0.0;
    let mut t1164: f32 = 0.0;
    let mut t1168: f32 = 0.0;
    let mut t1169: f32 = 0.0;
    let mut t1170: f32 = 0.0;
    let mut t1171: f32 = 0.0;
    let mut t1172: f32 = 0.0;
    let mut t1173: f32 = 0.0;
    let mut t1174: bool = false;
    let mut t1175: f32 = 0.0;
    let mut t1176: f32 = 0.0;
    let mut t1177: f32 = 0.0;
    let mut t1178: f32 = 0.0;
    let mut t1179: f32 = 0.0;
    let mut t1180: f32 = 0.0;
    let mut t1181: f32 = 0.0;
    let mut t1182: f32 = 0.0;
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
    let mut t1210: bool = false;
    let mut t1212: bool = false;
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
    let mut t1235: f32 = 0.0;
    let mut t1236: f32 = 0.0;
    let mut t1237: f32 = 0.0;
    let mut t1238: f32 = 0.0;
    let mut t1239: f32 = 0.0;
    let mut t1240: f32 = 0.0;
    let mut t1241: f32 = 0.0;
    let mut t1242: f32 = 0.0;
    let mut t1243: f32 = 0.0;
    let mut t1244: f32 = 0.0;
    let mut t1245: f32 = 0.0;
    let mut t1246: f32 = 0.0;
    let mut t1247: f32 = 0.0;
    let mut t1248: f32 = 0.0;
    let mut t1249: f32 = 0.0;
    let mut t1250: f32 = 0.0;
    let mut t1251: f32 = 0.0;
    let mut t1252: f32 = 0.0;
    let mut t1253: f32 = 0.0;
    let mut t1254: f32 = 0.0;
    let mut t1255: f32 = 0.0;
    let mut t1256: f32 = 0.0;
    let mut t1257: f32 = 0.0;
    let mut t1258: f32 = 0.0;
    let mut t1259: f32 = 0.0;
    let mut t1260: f32 = 0.0;
    let mut t1261: f32 = 0.0;
    let mut t1211: bool = false;
    let mut t1213: bool = false;
    t1162 = (v.state.vec(0x58)[0] - origin[0]);
    t1163 = (v.state.vec(0x58)[1] - origin[1]);
    t1164 = (v.state.vec(0x58)[2] - origin[2]);
    t1168 = (t1162 * t1162);
    t1169 = (t1164 * t1164);
    t1170 = (t1168 + t1169);
    t1171 = v.param(24);
    t1172 = (t1171 + 8.5_f32);
    t1173 = (t1172 * t1172);
    t1174 = !(t1173 > t1170);
    if t1174 {
    } else {
        scratch[0] = axis[0];
        scratch[1] = axis[1];
        scratch[2] = axis[2];
        t1175 = (axis[1] * 0.0_f32);
        t1176 = (axis[0] * 0.0_f32);
        t1177 = (axis[2] * 0.0_f32);
        t1178 = (axis[2] - t1175);
        t1179 = (t1175 - axis[0]);
        t1180 = (t1176 - t1177);
        t1181 = (t1178 * t1178);
        t1182 = (t1180 * t1180);
        t1183 = (t1182 + t1181);
        t1184 = (t1179 * t1179);
        t1185 = (t1183 + t1184);
        t1186 = sqrt(t1185);
        t1187 = (t1186 + 0.0010000000474974513_f32);
        t1188 = (t1178 / t1187);
        t1189 = (t1180 / t1187);
        t1190 = (t1179 / t1187);
        t1191 = (t1188 * axis[1]);
        t1192 = (t1188 * axis[2]);
        t1193 = (t1190 * axis[1]);
        t1194 = (t1189 * axis[0]);
        t1195 = (t1194 - t1191);
        t1196 = (t1190 * axis[0]);
        t1197 = (t1192 - t1196);
        t1198 = (t1189 * axis[2]);
        t1199 = (t1193 - t1198);
        t1200 = (t1163 * axis[1]);
        t1201 = (t1162 * t1188);
        t1202 = (t1163 * t1189);
        t1203 = (t1162 * axis[0]);
        t1204 = (t1202 + t1201);
        t1205 = (t1164 * axis[2]);
        t1206 = (t1164 * t1190);
        t1207 = (t1203 + t1200);
        t1208 = (t1204 + t1206);
        t1209 = (t1207 + t1205);
        t1210 = !(t1208 > -6.0_f32);
        if t1210 {
        } else {
            t1211 = !(6.0_f32 > t1208);
            if t1211 {
            } else {
                geometry_contact(
                    v,
                    w,
                    "plane",
                    [origin[0], origin[1], origin[2]],
                    Some([axis[0], axis[1], axis[2]]),
                    Response {
                        thickness: 6.0_f32,
                        friction: 1.0_f32,
                        bounce: 1.5_f32,
                        correction: 1.0_f32,
                    },
                    0,
                );
            }
        }
        t1212 = !(t1209 > -6.0_f32);
        if t1212 {
        } else {
            t1213 = !(6.0_f32 > t1209);
            if t1213 {
            } else {
                geometry_contact(
                    v,
                    w,
                    "plane",
                    [origin[0], origin[1], origin[2]],
                    Some([t1188, t1189, t1190]),
                    Response {
                        thickness: 6.0_f32,
                        friction: 1.0_f32,
                        bounce: 1.5_f32,
                        correction: 1.0_f32,
                    },
                    0,
                );
            }
        }
        t1214 = (axis[0] * 6.0_f32);
        t1215 = (axis[1] * 6.0_f32);
        t1216 = (axis[2] * 6.0_f32);
        t1217 = (t1188 * 6.0_f32);
        t1218 = (t1189 * 6.0_f32);
        t1219 = (t1190 * 6.0_f32);
        t1220 = (t1217 + origin[0]);
        t1221 = (t1218 + origin[1]);
        t1222 = (t1219 + origin[2]);
        t1223 = (t1214 + t1220);
        t1224 = (t1215 + t1221);
        t1225 = (t1216 + t1222);
        geometry_contact(
            v,
            w,
            "line",
            [t1223, t1224, t1225],
            Some([t1199, t1197, t1195]),
            Response {
                thickness: 0.0_f32,
                friction: 1.0_f32,
                bounce: 1.5_f32,
                correction: 1.0_f32,
            },
            0,
        );
        t1226 = (axis[0] * 6.0_f32);
        t1227 = (axis[1] * 6.0_f32);
        t1228 = (axis[2] * 6.0_f32);
        t1229 = (t1188 * 6.0_f32);
        t1230 = (t1189 * 6.0_f32);
        t1231 = (t1190 * 6.0_f32);
        t1232 = (origin[0] - t1229);
        t1233 = (origin[1] - t1230);
        t1234 = (origin[2] - t1231);
        t1235 = (t1226 + t1232);
        t1236 = (t1227 + t1233);
        t1237 = (t1228 + t1234);
        geometry_contact(
            v,
            w,
            "line",
            [t1235, t1236, t1237],
            Some([t1199, t1197, t1195]),
            Response {
                thickness: 0.0_f32,
                friction: 1.0_f32,
                bounce: 1.5_f32,
                correction: 1.0_f32,
            },
            0,
        );
        t1238 = (axis[0] * 6.0_f32);
        t1239 = (axis[1] * 6.0_f32);
        t1240 = (axis[2] * 6.0_f32);
        t1241 = (t1188 * 6.0_f32);
        t1242 = (t1189 * 6.0_f32);
        t1243 = (t1190 * 6.0_f32);
        t1244 = (t1241 + origin[0]);
        t1245 = (t1242 + origin[1]);
        t1246 = (t1243 + origin[2]);
        t1247 = (t1244 - t1238);
        t1248 = (t1245 - t1239);
        t1249 = (t1246 - t1240);
        geometry_contact(
            v,
            w,
            "line",
            [t1247, t1248, t1249],
            Some([t1199, t1197, t1195]),
            Response {
                thickness: 0.0_f32,
                friction: 1.0_f32,
                bounce: 1.5_f32,
                correction: 1.0_f32,
            },
            0,
        );
        t1250 = (axis[0] * 6.0_f32);
        t1251 = (axis[1] * 6.0_f32);
        t1252 = (axis[2] * 6.0_f32);
        t1253 = (t1188 * 6.0_f32);
        t1254 = (t1189 * 6.0_f32);
        t1255 = (t1190 * 6.0_f32);
        t1256 = (origin[0] - t1253);
        t1257 = (origin[1] - t1254);
        t1258 = (origin[2] - t1255);
        t1259 = (t1256 - t1250);
        t1260 = (t1257 - t1251);
        t1261 = (t1258 - t1252);
        geometry_contact(
            v,
            w,
            "line",
            [t1259, t1260, t1261],
            Some([t1199, t1197, t1195]),
            Response {
                thickness: 0.0_f32,
                friction: 1.0_f32,
                bounce: 1.5_f32,
                correction: 1.0_f32,
            },
            0,
        );
    }
    return;
}
fn kind_14(v: &mut Vehicle, w: &mut World, origin: V3, axis: V3, scratch: &mut V3) {
    let mut t1262: f32 = 0.0;
    let mut t1263: f32 = 0.0;
    let mut t1264: f32 = 0.0;
    let mut t1268: f32 = 0.0;
    let mut t1269: f32 = 0.0;
    let mut t1270: f32 = 0.0;
    let mut t1271: f32 = 0.0;
    let mut t1272: f32 = 0.0;
    let mut t1273: f32 = 0.0;
    let mut t1274: bool = false;
    let mut t1275: f32 = 0.0;
    let mut t1276: f32 = 0.0;
    let mut t1277: f32 = 0.0;
    let mut t1278: f32 = 0.0;
    let mut t1279: f32 = 0.0;
    let mut t1280: f32 = 0.0;
    let mut t1281: f32 = 0.0;
    let mut t1282: f32 = 0.0;
    let mut t1283: f32 = 0.0;
    let mut t1284: f32 = 0.0;
    let mut t1285: f32 = 0.0;
    let mut t1286: f32 = 0.0;
    let mut t1287: f32 = 0.0;
    let mut t1288: f32 = 0.0;
    let mut t1289: f32 = 0.0;
    let mut t1290: f32 = 0.0;
    let mut t1291: f32 = 0.0;
    let mut t1292: f32 = 0.0;
    let mut t1293: f32 = 0.0;
    let mut t1294: f32 = 0.0;
    let mut t1295: f32 = 0.0;
    let mut t1296: f32 = 0.0;
    let mut t1297: f32 = 0.0;
    let mut t1298: f32 = 0.0;
    let mut t1299: f32 = 0.0;
    let mut t1300: f32 = 0.0;
    let mut t1301: f32 = 0.0;
    let mut t1302: f32 = 0.0;
    let mut t1303: f32 = 0.0;
    let mut t1304: f32 = 0.0;
    let mut t1305: f32 = 0.0;
    let mut t1306: f32 = 0.0;
    let mut t1307: f32 = 0.0;
    let mut t1308: f32 = 0.0;
    let mut t1309: f32 = 0.0;
    let mut t1310: f32 = 0.0;
    let mut t1311: f32 = 0.0;
    let mut t1312: f32 = 0.0;
    let mut t1313: f32 = 0.0;
    let mut t1314: f32 = 0.0;
    let mut t1315: bool = false;
    let mut t1568: bool = false;
    let mut t1593: bool = false;
    let mut t1618: f32 = 0.0;
    let mut t1619: f32 = 0.0;
    let mut t1620: f32 = 0.0;
    let mut t1621: f32 = 0.0;
    let mut t1622: f32 = 0.0;
    let mut t1623: f32 = 0.0;
    let mut t1624: f32 = 0.0;
    let mut t1625: f32 = 0.0;
    let mut t1626: f32 = 0.0;
    let mut t1627: f32 = 0.0;
    let mut t1628: f32 = 0.0;
    let mut t1629: f32 = 0.0;
    let mut t1630: f32 = 0.0;
    let mut t1631: f32 = 0.0;
    let mut t1632: f32 = 0.0;
    let mut t1633: f32 = 0.0;
    let mut t1634: f32 = 0.0;
    let mut t1635: f32 = 0.0;
    let mut t1636: f32 = 0.0;
    let mut t1637: f32 = 0.0;
    let mut t1638: f32 = 0.0;
    let mut t1639: f32 = 0.0;
    let mut t1640: f32 = 0.0;
    let mut t1641: f32 = 0.0;
    let mut t1642: f32 = 0.0;
    let mut t1643: f32 = 0.0;
    let mut t1644: f32 = 0.0;
    let mut t1645: f32 = 0.0;
    let mut t1646: f32 = 0.0;
    let mut t1647: f32 = 0.0;
    let mut t1648: f32 = 0.0;
    let mut t1649: f32 = 0.0;
    let mut t1650: f32 = 0.0;
    let mut t1651: f32 = 0.0;
    let mut t1652: f32 = 0.0;
    let mut t1653: f32 = 0.0;
    let mut t1654: f32 = 0.0;
    let mut t1655: f32 = 0.0;
    let mut t1656: f32 = 0.0;
    let mut t1657: f32 = 0.0;
    let mut t1658: f32 = 0.0;
    let mut t1659: f32 = 0.0;
    let mut t1660: f32 = 0.0;
    let mut t1661: f32 = 0.0;
    let mut t1662: f32 = 0.0;
    let mut t1663: f32 = 0.0;
    let mut t1664: f32 = 0.0;
    let mut t1665: f32 = 0.0;
    let mut t1666: f32 = 0.0;
    let mut t1667: f32 = 0.0;
    let mut t1668: f32 = 0.0;
    let mut t1669: f32 = 0.0;
    let mut t1670: f32 = 0.0;
    let mut t1671: f32 = 0.0;
    let mut t1672: f32 = 0.0;
    let mut t1673: f32 = 0.0;
    let mut t1674: f32 = 0.0;
    let mut t1675: f32 = 0.0;
    let mut t1676: f32 = 0.0;
    let mut t1677: f32 = 0.0;
    let mut t1678: f32 = 0.0;
    let mut t1679: f32 = 0.0;
    let mut t1680: f32 = 0.0;
    let mut t1681: f32 = 0.0;
    let mut t1682: f32 = 0.0;
    let mut t1683: f32 = 0.0;
    let mut t1684: f32 = 0.0;
    let mut t1685: f32 = 0.0;
    let mut t1686: f32 = 0.0;
    let mut t1687: f32 = 0.0;
    let mut t1688: f32 = 0.0;
    let mut t1689: f32 = 0.0;
    let mut t1316: bool = false;
    let mut t1369: bool = false;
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
    let mut t1588: f32 = 0.0;
    let mut t1589: f32 = 0.0;
    let mut t1590: f32 = 0.0;
    let mut t1591: f32 = 0.0;
    let mut t1592: f32 = 0.0;
    let mut t1594: f32 = 0.0;
    let mut t1595: f32 = 0.0;
    let mut t1596: f32 = 0.0;
    let mut t1597: f32 = 0.0;
    let mut t1598: f32 = 0.0;
    let mut t1599: f32 = 0.0;
    let mut t1600: f32 = 0.0;
    let mut t1601: f32 = 0.0;
    let mut t1602: f32 = 0.0;
    let mut t1603: f32 = 0.0;
    let mut t1604: f32 = 0.0;
    let mut t1605: f32 = 0.0;
    let mut t1606: f32 = 0.0;
    let mut t1607: f32 = 0.0;
    let mut t1608: f32 = 0.0;
    let mut t1609: f32 = 0.0;
    let mut t1610: f32 = 0.0;
    let mut t1611: f32 = 0.0;
    let mut t1612: f32 = 0.0;
    let mut t1613: f32 = 0.0;
    let mut t1614: f32 = 0.0;
    let mut t1615: f32 = 0.0;
    let mut t1616: f32 = 0.0;
    let mut t1617: f32 = 0.0;
    let mut t1317: bool = false;
    let mut t1370: bool = false;
    let mut t1423: bool = false;
    let mut t1430: bool = false;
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
    let mut t1461: bool = false;
    let mut t1318: f32 = 0.0;
    let mut t1319: f32 = 0.0;
    let mut t1320: bool = false;
    let mut t1333: f32 = 0.0;
    let mut t1334: f32 = 0.0;
    let mut t1335: f32 = 0.0;
    let mut t1336: f32 = 0.0;
    let mut t1337: f32 = 0.0;
    let mut t1338: f32 = 0.0;
    let mut t1339: f32 = 0.0;
    let mut t1340: f32 = 0.0;
    let mut t1341: f32 = 0.0;
    let mut t1342: f32 = 0.0;
    let mut t1343: f32 = 0.0;
    let mut t1344: f32 = 0.0;
    let mut t1345: f32 = 0.0;
    let mut t1346: f32 = 0.0;
    let mut t1347: f32 = 0.0;
    let mut t1348: f32 = 0.0;
    let mut t1349: f32 = 0.0;
    let mut t1350: f32 = 0.0;
    let mut t1351: f32 = 0.0;
    let mut t1352: f32 = 0.0;
    let mut t1353: f32 = 0.0;
    let mut t1354: f32 = 0.0;
    let mut t1355: f32 = 0.0;
    let mut t1356: f32 = 0.0;
    let mut t1357: f32 = 0.0;
    let mut t1358: f32 = 0.0;
    let mut t1359: f32 = 0.0;
    let mut t1360: f32 = 0.0;
    let mut t1361: f32 = 0.0;
    let mut t1362: f32 = 0.0;
    let mut t1363: f32 = 0.0;
    let mut t1364: f32 = 0.0;
    let mut t1365: f32 = 0.0;
    let mut t1366: f32 = 0.0;
    let mut t1367: f32 = 0.0;
    let mut t1368: f32 = 0.0;
    let mut t1371: bool = false;
    let mut t1424: f32 = 0.0;
    let mut t1425: f32 = 0.0;
    let mut t1426: f32 = 0.0;
    let mut t1427: f32 = 0.0;
    let mut t1428: f32 = 0.0;
    let mut t1429: f32 = 0.0;
    let mut t1431: f32 = 0.0;
    let mut t1432: f32 = 0.0;
    let mut t1433: f32 = 0.0;
    let mut t1434: f32 = 0.0;
    let mut t1435: f32 = 0.0;
    let mut t1436: f32 = 0.0;
    let mut t1462: bool = false;
    let mut t1491: bool = false;
    let mut t1321: f32 = 0.0;
    let mut t1322: f32 = 0.0;
    let mut t1323: f32 = 0.0;
    let mut t1324: f32 = 0.0;
    let mut t1325: f32 = 0.0;
    let mut t1326: f32 = 0.0;
    let mut t1327: f32 = 0.0;
    let mut t1328: f32 = 0.0;
    let mut t1329: f32 = 0.0;
    let mut t1330: f32 = 0.0;
    let mut t1331: f32 = 0.0;
    let mut t1332: f32 = 0.0;
    let mut t1372: f32 = 0.0;
    let mut t1373: f32 = 0.0;
    let mut t1374: bool = false;
    let mut t1387: f32 = 0.0;
    let mut t1388: f32 = 0.0;
    let mut t1389: f32 = 0.0;
    let mut t1390: f32 = 0.0;
    let mut t1391: f32 = 0.0;
    let mut t1392: f32 = 0.0;
    let mut t1393: f32 = 0.0;
    let mut t1394: f32 = 0.0;
    let mut t1395: f32 = 0.0;
    let mut t1396: f32 = 0.0;
    let mut t1397: f32 = 0.0;
    let mut t1398: f32 = 0.0;
    let mut t1399: f32 = 0.0;
    let mut t1400: f32 = 0.0;
    let mut t1401: f32 = 0.0;
    let mut t1402: f32 = 0.0;
    let mut t1403: f32 = 0.0;
    let mut t1404: f32 = 0.0;
    let mut t1405: f32 = 0.0;
    let mut t1406: f32 = 0.0;
    let mut t1407: f32 = 0.0;
    let mut t1408: f32 = 0.0;
    let mut t1409: f32 = 0.0;
    let mut t1410: f32 = 0.0;
    let mut t1411: f32 = 0.0;
    let mut t1412: f32 = 0.0;
    let mut t1413: f32 = 0.0;
    let mut t1414: f32 = 0.0;
    let mut t1415: f32 = 0.0;
    let mut t1416: f32 = 0.0;
    let mut t1417: f32 = 0.0;
    let mut t1418: f32 = 0.0;
    let mut t1419: f32 = 0.0;
    let mut t1420: f32 = 0.0;
    let mut t1421: f32 = 0.0;
    let mut t1422: f32 = 0.0;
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
    let mut t1492: bool = false;
    let mut t1375: f32 = 0.0;
    let mut t1376: f32 = 0.0;
    let mut t1377: f32 = 0.0;
    let mut t1378: f32 = 0.0;
    let mut t1379: f32 = 0.0;
    let mut t1380: f32 = 0.0;
    let mut t1381: f32 = 0.0;
    let mut t1382: f32 = 0.0;
    let mut t1383: f32 = 0.0;
    let mut t1384: f32 = 0.0;
    let mut t1385: f32 = 0.0;
    let mut t1386: f32 = 0.0;
    let mut t1493: f32 = 0.0;
    let mut t1494: f32 = 0.0;
    let mut t1495: bool = false;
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
    t1262 = (v.state.vec(0x58)[0] - origin[0]);
    t1263 = (v.state.vec(0x58)[1] - origin[1]);
    t1264 = (v.state.vec(0x58)[2] - origin[2]);
    t1268 = (t1262 * t1262);
    t1269 = (t1264 * t1264);
    t1270 = (t1268 + t1269);
    t1271 = v.param(24);
    t1272 = (t1271 + 9.5_f32);
    t1273 = (t1272 * t1272);
    t1274 = !(t1273 > t1270);
    if t1274 {
    } else {
        scratch[0] = axis[0];
        scratch[1] = axis[1];
        scratch[2] = axis[2];
        t1275 = (axis[1] * 0.0_f32);
        t1276 = (axis[0] * 0.0_f32);
        t1277 = (axis[2] * 0.0_f32);
        t1278 = (axis[2] - t1275);
        t1279 = (t1275 - axis[0]);
        t1280 = (t1276 - t1277);
        t1281 = (t1278 * t1278);
        t1282 = (t1280 * t1280);
        t1283 = (t1282 + t1281);
        t1284 = (t1279 * t1279);
        t1285 = (t1283 + t1284);
        t1286 = sqrt(t1285);
        t1287 = (t1286 + 0.0010000000474974513_f32);
        t1288 = (t1278 / t1287);
        t1289 = (t1280 / t1287);
        t1290 = (t1279 / t1287);
        t1291 = (t1288 * axis[1]);
        t1292 = (t1288 * axis[2]);
        t1293 = (t1290 * axis[1]);
        t1294 = (t1289 * axis[0]);
        t1295 = (t1294 - t1291);
        t1296 = (t1290 * axis[0]);
        t1297 = (t1292 - t1296);
        t1298 = (t1289 * axis[2]);
        t1299 = (t1293 - t1298);
        t1300 = (t1263 * t1289);
        t1301 = (t1262 * t1288);
        t1302 = (t1300 + t1301);
        t1303 = (t1264 * t1290);
        t1304 = (t1262 * axis[0]);
        t1305 = (t1302 + t1303);
        t1306 = (t1263 * axis[1]);
        t1307 = (t1304 + t1306);
        t1308 = (t1264 * axis[2]);
        t1309 = (t1307 + t1308);
        t1310 = (t1263 * t1297);
        t1311 = (t1262 * t1299);
        t1312 = (t1264 * t1295);
        t1313 = (t1310 + t1311);
        t1314 = (t1313 + t1312);
        t1315 = !(t1305 > -7.800000190734863_f32);
        if t1315 {
            t1316 = !(t1309 > -4.800000190734863_f32);
            if t1316 {
            } else {
                t1317 = !(4.800000190734863_f32 > t1309);
                if t1317 {
                } else {
                    t1318 = (t1309 * 0.46875_f32);
                    t1319 = (t1318 + t1314);
                    t1320 = !(4.25_f32 > t1319);
                    if t1320 {
                    } else {
                        t1321 = (t1288 * 7.800000190734863_f32);
                        t1322 = (t1289 * 7.800000190734863_f32);
                        t1323 = (t1290 * 7.800000190734863_f32);
                        t1324 = (t1321 + origin[0]);
                        t1325 = (t1322 + origin[1]);
                        t1326 = (t1323 + origin[2]);
                        geometry_contact(
                            v,
                            w,
                            "plane",
                            [t1324, t1325, t1326],
                            Some([t1288, t1289, t1290]),
                            Response {
                                thickness: 0.20000000298023224_f32,
                                friction: 1.0_f32,
                                bounce: 1.5_f32,
                                correction: 1.0_f32,
                            },
                            0,
                        );
                        t1327 = (t1288 * 7.800000190734863_f32);
                        t1328 = (t1289 * 7.800000190734863_f32);
                        t1329 = (t1290 * 7.800000190734863_f32);
                        t1330 = (origin[0] - t1327);
                        t1331 = (origin[1] - t1328);
                        t1332 = (origin[2] - t1329);
                        geometry_contact(
                            v,
                            w,
                            "plane",
                            [t1330, t1331, t1332],
                            Some([t1288, t1289, t1290]),
                            Response {
                                thickness: 0.20000000298023224_f32,
                                friction: 1.0_f32,
                                bounce: 1.5_f32,
                                correction: 1.0_f32,
                            },
                            0,
                        );
                    }
                    t1333 = (axis[0] * 2.0_f32);
                    t1334 = (axis[1] * 2.0_f32);
                    t1335 = (axis[2] * 2.0_f32);
                    t1336 = (t1333 - t1299);
                    t1337 = (t1334 - t1297);
                    t1338 = (t1335 - t1295);
                    t1339 = (t1299 * 4.25_f32);
                    t1340 = (t1297 * 4.25_f32);
                    t1341 = (t1295 * 4.25_f32);
                    t1342 = (t1288 * 7.800000190734863_f32);
                    t1343 = (t1289 * 7.800000190734863_f32);
                    t1344 = (t1290 * 7.800000190734863_f32);
                    t1345 = (t1342 + origin[0]);
                    t1346 = (t1343 + origin[1]);
                    t1347 = (t1344 + origin[2]);
                    t1348 = (t1339 + t1345);
                    t1349 = (t1340 + t1346);
                    t1350 = (t1341 + t1347);
                    geometry_contact(
                        v,
                        w,
                        "line",
                        [t1348, t1349, t1350],
                        Some([t1336, t1337, t1338]),
                        Response {
                            thickness: 0.20000000298023224_f32,
                            friction: 1.0_f32,
                            bounce: 1.5_f32,
                            correction: 1.0_f32,
                        },
                        0,
                    );
                    t1351 = (axis[0] * 2.0_f32);
                    t1352 = (axis[1] * 2.0_f32);
                    t1353 = (axis[2] * 2.0_f32);
                    t1354 = (t1351 - t1299);
                    t1355 = (t1352 - t1297);
                    t1356 = (t1353 - t1295);
                    t1357 = (t1299 * 4.25_f32);
                    t1358 = (t1297 * 4.25_f32);
                    t1359 = (t1295 * 4.25_f32);
                    t1360 = (t1288 * 7.800000190734863_f32);
                    t1361 = (t1289 * 7.800000190734863_f32);
                    t1362 = (t1290 * 7.800000190734863_f32);
                    t1363 = (origin[0] - t1360);
                    t1364 = (origin[1] - t1361);
                    t1365 = (origin[2] - t1362);
                    t1366 = (t1357 + t1363);
                    t1367 = (t1358 + t1364);
                    t1368 = (t1359 + t1365);
                    geometry_contact(
                        v,
                        w,
                        "line",
                        [t1366, t1367, t1368],
                        Some([t1354, t1355, t1356]),
                        Response {
                            thickness: 0.20000000298023224_f32,
                            friction: 1.0_f32,
                            bounce: 1.5_f32,
                            correction: 1.0_f32,
                        },
                        0,
                    );
                }
            }
        } else {
            t1369 = !(7.800000190734863_f32 > t1305);
            if t1369 {
                t1370 = !(t1309 > -4.800000190734863_f32);
                if t1370 {
                } else {
                    t1371 = !(4.800000190734863_f32 > t1309);
                    if t1371 {
                    } else {
                        t1372 = (t1309 * 0.46875_f32);
                        t1373 = (t1372 + t1314);
                        t1374 = !(4.25_f32 > t1373);
                        if t1374 {
                        } else {
                            t1375 = (t1288 * 7.800000190734863_f32);
                            t1376 = (t1289 * 7.800000190734863_f32);
                            t1377 = (t1290 * 7.800000190734863_f32);
                            t1378 = (t1375 + origin[0]);
                            t1379 = (t1376 + origin[1]);
                            t1380 = (t1377 + origin[2]);
                            geometry_contact(
                                v,
                                w,
                                "plane",
                                [t1378, t1379, t1380],
                                Some([t1288, t1289, t1290]),
                                Response {
                                    thickness: 0.20000000298023224_f32,
                                    friction: 1.0_f32,
                                    bounce: 1.5_f32,
                                    correction: 1.0_f32,
                                },
                                0,
                            );
                            t1381 = (t1288 * 7.800000190734863_f32);
                            t1382 = (t1289 * 7.800000190734863_f32);
                            t1383 = (t1290 * 7.800000190734863_f32);
                            t1384 = (origin[0] - t1381);
                            t1385 = (origin[1] - t1382);
                            t1386 = (origin[2] - t1383);
                            geometry_contact(
                                v,
                                w,
                                "plane",
                                [t1384, t1385, t1386],
                                Some([t1288, t1289, t1290]),
                                Response {
                                    thickness: 0.20000000298023224_f32,
                                    friction: 1.0_f32,
                                    bounce: 1.5_f32,
                                    correction: 1.0_f32,
                                },
                                0,
                            );
                        }
                        t1387 = (axis[0] * 2.0_f32);
                        t1388 = (axis[1] * 2.0_f32);
                        t1389 = (axis[2] * 2.0_f32);
                        t1390 = (t1387 - t1299);
                        t1391 = (t1388 - t1297);
                        t1392 = (t1389 - t1295);
                        t1393 = (t1299 * 4.25_f32);
                        t1394 = (t1297 * 4.25_f32);
                        t1395 = (t1295 * 4.25_f32);
                        t1396 = (t1288 * 7.800000190734863_f32);
                        t1397 = (t1289 * 7.800000190734863_f32);
                        t1398 = (t1290 * 7.800000190734863_f32);
                        t1399 = (t1396 + origin[0]);
                        t1400 = (t1397 + origin[1]);
                        t1401 = (t1398 + origin[2]);
                        t1402 = (t1393 + t1399);
                        t1403 = (t1394 + t1400);
                        t1404 = (t1395 + t1401);
                        geometry_contact(
                            v,
                            w,
                            "line",
                            [t1402, t1403, t1404],
                            Some([t1390, t1391, t1392]),
                            Response {
                                thickness: 0.20000000298023224_f32,
                                friction: 1.0_f32,
                                bounce: 1.5_f32,
                                correction: 1.0_f32,
                            },
                            0,
                        );
                        t1405 = (axis[0] * 2.0_f32);
                        t1406 = (axis[1] * 2.0_f32);
                        t1407 = (axis[2] * 2.0_f32);
                        t1408 = (t1405 - t1299);
                        t1409 = (t1406 - t1297);
                        t1410 = (t1407 - t1295);
                        t1411 = (t1299 * 4.25_f32);
                        t1412 = (t1297 * 4.25_f32);
                        t1413 = (t1295 * 4.25_f32);
                        t1414 = (t1288 * 7.800000190734863_f32);
                        t1415 = (t1289 * 7.800000190734863_f32);
                        t1416 = (t1290 * 7.800000190734863_f32);
                        t1417 = (origin[0] - t1414);
                        t1418 = (origin[1] - t1415);
                        t1419 = (origin[2] - t1416);
                        t1420 = (t1411 + t1417);
                        t1421 = (t1412 + t1418);
                        t1422 = (t1413 + t1419);
                        geometry_contact(
                            v,
                            w,
                            "line",
                            [t1420, t1421, t1422],
                            Some([t1408, t1409, t1410]),
                            Response {
                                thickness: 0.20000000298023224_f32,
                                friction: 1.0_f32,
                                bounce: 1.5_f32,
                                correction: 1.0_f32,
                            },
                            0,
                        );
                    }
                }
            } else {
                t1423 = !(2.0_f32 > t1314);
                if t1423 {
                } else {
                    t1424 = (axis[0] * 4.800000190734863_f32);
                    t1425 = (axis[1] * 4.800000190734863_f32);
                    t1426 = (axis[2] * 4.800000190734863_f32);
                    t1427 = (t1424 + origin[0]);
                    t1428 = (t1425 + origin[1]);
                    t1429 = (t1426 + origin[2]);
                    geometry_contact(
                        v,
                        w,
                        "plane",
                        [t1427, t1428, t1429],
                        Some([axis[0], axis[1], axis[2]]),
                        Response {
                            thickness: 0.20000000298023224_f32,
                            friction: 1.0_f32,
                            bounce: 1.5_f32,
                            correction: 1.0_f32,
                        },
                        0,
                    );
                }
                t1430 = !(6.5_f32 > t1314);
                if t1430 {
                } else {
                    t1431 = (axis[0] * 4.800000190734863_f32);
                    t1432 = (axis[1] * 4.800000190734863_f32);
                    t1433 = (axis[2] * 4.800000190734863_f32);
                    t1434 = (origin[0] - t1431);
                    t1435 = (origin[1] - t1432);
                    t1436 = (origin[2] - t1433);
                    geometry_contact(
                        v,
                        w,
                        "plane",
                        [t1434, t1435, t1436],
                        Some([axis[0], axis[1], axis[2]]),
                        Response {
                            thickness: 0.20000000298023224_f32,
                            friction: 1.0_f32,
                            bounce: 1.5_f32,
                            correction: 1.0_f32,
                        },
                        0,
                    );
                }
                t1437 = (t1299 * 2.0_f32);
                t1438 = (t1297 * 2.0_f32);
                t1439 = (t1295 * 2.0_f32);
                t1440 = (axis[0] * 4.800000190734863_f32);
                t1441 = (axis[1] * 4.800000190734863_f32);
                t1442 = (axis[2] * 4.800000190734863_f32);
                t1443 = (t1440 + origin[0]);
                t1444 = (t1441 + origin[1]);
                t1445 = (t1442 + origin[2]);
                t1446 = (t1437 + t1443);
                t1447 = (t1438 + t1444);
                t1448 = (t1439 + t1445);
                geometry_contact(
                    v,
                    w,
                    "line",
                    [t1446, t1447, t1448],
                    Some([t1288, t1289, t1290]),
                    Response {
                        thickness: 0.20000000298023224_f32,
                        friction: 1.0_f32,
                        bounce: 1.5_f32,
                        correction: 1.0_f32,
                    },
                    0,
                );
                t1449 = (t1299 * 6.5_f32);
                t1450 = (t1297 * 6.5_f32);
                t1451 = (t1295 * 6.5_f32);
                t1452 = (axis[0] * 4.800000190734863_f32);
                t1453 = (axis[1] * 4.800000190734863_f32);
                t1454 = (axis[2] * 4.800000190734863_f32);
                t1455 = (origin[0] - t1452);
                t1456 = (origin[1] - t1453);
                t1457 = (origin[2] - t1454);
                t1458 = (t1449 + t1455);
                t1459 = (t1450 + t1456);
                t1460 = (t1451 + t1457);
                geometry_contact(
                    v,
                    w,
                    "line",
                    [t1458, t1459, t1460],
                    Some([t1288, t1289, t1290]),
                    Response {
                        thickness: 0.20000000298023224_f32,
                        friction: 1.0_f32,
                        bounce: 1.5_f32,
                        correction: 1.0_f32,
                    },
                    0,
                );
                t1461 = !(t1309 > -4.800000190734863_f32);
                if t1461 {
                } else {
                    t1462 = !(4.800000190734863_f32 > t1309);
                    if t1462 {
                    } else {
                        t1463 = (axis[0] * 0.4472135901451111_f32);
                        t1464 = (axis[1] * 0.4472135901451111_f32);
                        t1465 = (axis[2] * 0.4472135901451111_f32);
                        t1466 = (t1299 * 0.8944271802902222_f32);
                        t1467 = (t1297 * 0.8944271802902222_f32);
                        t1468 = (t1295 * 0.8944271802902222_f32);
                        t1469 = (t1463 + t1466);
                        t1470 = (t1464 + t1467);
                        t1471 = (t1465 + t1468);
                        t1472 = (axis[0] * 5.0_f32);
                        t1473 = (axis[1] * 5.0_f32);
                        t1474 = (axis[2] * 5.0_f32);
                        t1475 = (t1299 * 1.0_f32);
                        t1476 = (t1297 * 1.0_f32);
                        t1477 = (t1295 * 1.0_f32);
                        t1478 = (t1475 + origin[0]);
                        t1479 = (t1476 + origin[1]);
                        t1480 = (t1477 + origin[2]);
                        t1481 = (t1472 + t1478);
                        t1482 = (t1473 + t1479);
                        t1483 = (t1474 + t1480);
                        t1484 = v.param(136);
                        geometry_contact(
                            v,
                            w,
                            "plane",
                            [t1481, t1482, t1483],
                            Some([t1469, t1470, t1471]),
                            Response {
                                thickness: 0.5_f32,
                                friction: t1484,
                                bounce: 0.30000001192092896_f32,
                                correction: 0.029999999329447746_f32,
                            },
                            3,
                        );
                    }
                    t1491 = !(t1309 > -4.800000190734863_f32);
                    if t1491 {
                    } else {
                        t1492 = !(4.800000190734863_f32 > t1309);
                        if t1492 {
                        } else {
                            t1493 = (t1309 * 0.46875_f32);
                            t1494 = (t1493 + t1314);
                            t1495 = !(4.25_f32 > t1494);
                            if t1495 {
                            } else {
                                t1496 = (t1288 * 7.800000190734863_f32);
                                t1497 = (t1289 * 7.800000190734863_f32);
                                t1498 = (t1290 * 7.800000190734863_f32);
                                t1499 = (t1496 + origin[0]);
                                t1500 = (t1497 + origin[1]);
                                t1501 = (t1498 + origin[2]);
                                geometry_contact(
                                    v,
                                    w,
                                    "plane",
                                    [t1499, t1500, t1501],
                                    Some([t1288, t1289, t1290]),
                                    Response {
                                        thickness: 0.20000000298023224_f32,
                                        friction: 1.0_f32,
                                        bounce: 1.5_f32,
                                        correction: 1.0_f32,
                                    },
                                    0,
                                );
                                t1502 = (t1288 * 7.800000190734863_f32);
                                t1503 = (t1289 * 7.800000190734863_f32);
                                t1504 = (t1290 * 7.800000190734863_f32);
                                t1505 = (origin[0] - t1502);
                                t1506 = (origin[1] - t1503);
                                t1507 = (origin[2] - t1504);
                                geometry_contact(
                                    v,
                                    w,
                                    "plane",
                                    [t1505, t1506, t1507],
                                    Some([t1288, t1289, t1290]),
                                    Response {
                                        thickness: 0.20000000298023224_f32,
                                        friction: 1.0_f32,
                                        bounce: 1.5_f32,
                                        correction: 1.0_f32,
                                    },
                                    0,
                                );
                            }
                            t1514 = (axis[0] * 2.0_f32);
                            t1515 = (axis[1] * 2.0_f32);
                            t1516 = (axis[2] * 2.0_f32);
                            t1517 = (t1514 - t1299);
                            t1518 = (t1515 - t1297);
                            t1519 = (t1516 - t1295);
                            t1520 = (t1299 * 4.25_f32);
                            t1521 = (t1297 * 4.25_f32);
                            t1522 = (t1295 * 4.25_f32);
                            t1523 = (t1288 * 7.800000190734863_f32);
                            t1524 = (t1289 * 7.800000190734863_f32);
                            t1525 = (t1290 * 7.800000190734863_f32);
                            t1526 = (t1523 + origin[0]);
                            t1527 = (t1524 + origin[1]);
                            t1528 = (t1525 + origin[2]);
                            t1529 = (t1520 + t1526);
                            t1530 = (t1521 + t1527);
                            t1531 = (t1522 + t1528);
                            geometry_contact(
                                v,
                                w,
                                "line",
                                [t1529, t1530, t1531],
                                Some([t1517, t1518, t1519]),
                                Response {
                                    thickness: 0.20000000298023224_f32,
                                    friction: 1.0_f32,
                                    bounce: 1.5_f32,
                                    correction: 1.0_f32,
                                },
                                0,
                            );
                            t1532 = (axis[0] * 2.0_f32);
                            t1533 = (axis[1] * 2.0_f32);
                            t1534 = (axis[2] * 2.0_f32);
                            t1535 = (t1532 - t1299);
                            t1536 = (t1533 - t1297);
                            t1537 = (t1534 - t1295);
                            t1538 = (t1299 * 4.25_f32);
                            t1539 = (t1297 * 4.25_f32);
                            t1540 = (t1295 * 4.25_f32);
                            t1541 = (t1288 * 7.800000190734863_f32);
                            t1542 = (t1289 * 7.800000190734863_f32);
                            t1543 = (t1290 * 7.800000190734863_f32);
                            t1544 = (origin[0] - t1541);
                            t1545 = (origin[1] - t1542);
                            t1546 = (origin[2] - t1543);
                            t1547 = (t1538 + t1544);
                            t1548 = (t1539 + t1545);
                            t1549 = (t1540 + t1546);
                            geometry_contact(
                                v,
                                w,
                                "line",
                                [t1547, t1548, t1549],
                                Some([t1535, t1536, t1537]),
                                Response {
                                    thickness: 0.20000000298023224_f32,
                                    friction: 1.0_f32,
                                    bounce: 1.5_f32,
                                    correction: 1.0_f32,
                                },
                                0,
                            );
                        }
                    }
                }
            }
        }
        t1568 = !(2.0_f32 > t1314);
        if t1568 {
        } else {
            t1569 = (axis[0] * 4.800000190734863_f32);
            t1570 = (axis[1] * 4.800000190734863_f32);
            t1571 = (axis[2] * 4.800000190734863_f32);
            t1572 = (t1288 * 7.800000190734863_f32);
            t1573 = (t1289 * 7.800000190734863_f32);
            t1574 = (t1290 * 7.800000190734863_f32);
            t1575 = (t1572 + origin[0]);
            t1576 = (t1573 + origin[1]);
            t1577 = (t1574 + origin[2]);
            t1578 = (t1569 + t1575);
            t1579 = (t1570 + t1576);
            t1580 = (t1571 + t1577);
            geometry_contact(
                v,
                w,
                "line",
                [t1578, t1579, t1580],
                Some([t1299, t1297, t1295]),
                Response {
                    thickness: 0.20000000298023224_f32,
                    friction: 1.0_f32,
                    bounce: 1.5_f32,
                    correction: 1.0_f32,
                },
                0,
            );
            t1581 = (axis[0] * 4.800000190734863_f32);
            t1582 = (axis[1] * 4.800000190734863_f32);
            t1583 = (axis[2] * 4.800000190734863_f32);
            t1584 = (t1288 * 7.800000190734863_f32);
            t1585 = (t1289 * 7.800000190734863_f32);
            t1586 = (t1290 * 7.800000190734863_f32);
            t1587 = (origin[0] - t1584);
            t1588 = (origin[1] - t1585);
            t1589 = (origin[2] - t1586);
            t1590 = (t1581 + t1587);
            t1591 = (t1582 + t1588);
            t1592 = (t1583 + t1589);
            geometry_contact(
                v,
                w,
                "line",
                [t1590, t1591, t1592],
                Some([t1299, t1297, t1295]),
                Response {
                    thickness: 0.20000000298023224_f32,
                    friction: 1.0_f32,
                    bounce: 1.5_f32,
                    correction: 1.0_f32,
                },
                0,
            );
        }
        t1593 = !(6.5_f32 > t1314);
        if t1593 {
        } else {
            t1594 = (axis[0] * 4.800000190734863_f32);
            t1595 = (axis[1] * 4.800000190734863_f32);
            t1596 = (axis[2] * 4.800000190734863_f32);
            t1597 = (t1288 * 7.800000190734863_f32);
            t1598 = (t1289 * 7.800000190734863_f32);
            t1599 = (t1290 * 7.800000190734863_f32);
            t1600 = (t1597 + origin[0]);
            t1601 = (t1598 + origin[1]);
            t1602 = (t1599 + origin[2]);
            t1603 = (t1600 - t1594);
            t1604 = (t1601 - t1595);
            t1605 = (t1602 - t1596);
            geometry_contact(
                v,
                w,
                "line",
                [t1603, t1604, t1605],
                Some([t1299, t1297, t1295]),
                Response {
                    thickness: 0.20000000298023224_f32,
                    friction: 1.0_f32,
                    bounce: 1.5_f32,
                    correction: 1.0_f32,
                },
                0,
            );
            t1606 = (axis[0] * 4.800000190734863_f32);
            t1607 = (axis[1] * 4.800000190734863_f32);
            t1608 = (axis[2] * 4.800000190734863_f32);
            t1609 = (t1288 * 7.800000190734863_f32);
            t1610 = (t1289 * 7.800000190734863_f32);
            t1611 = (t1290 * 7.800000190734863_f32);
            t1612 = (origin[0] - t1609);
            t1613 = (origin[1] - t1610);
            t1614 = (origin[2] - t1611);
            t1615 = (t1612 - t1606);
            t1616 = (t1613 - t1607);
            t1617 = (t1614 - t1608);
            geometry_contact(
                v,
                w,
                "line",
                [t1615, t1616, t1617],
                Some([t1299, t1297, t1295]),
                Response {
                    thickness: 0.20000000298023224_f32,
                    friction: 1.0_f32,
                    bounce: 1.5_f32,
                    correction: 1.0_f32,
                },
                0,
            );
        }
        t1618 = (t1299 * 2.0_f32);
        t1619 = (t1297 * 2.0_f32);
        t1620 = (t1295 * 2.0_f32);
        t1621 = (axis[0] * 4.800000190734863_f32);
        t1622 = (axis[1] * 4.800000190734863_f32);
        t1623 = (axis[2] * 4.800000190734863_f32);
        t1624 = (t1288 * 7.800000190734863_f32);
        t1625 = (t1289 * 7.800000190734863_f32);
        t1626 = (t1290 * 7.800000190734863_f32);
        t1627 = (t1624 + origin[0]);
        t1628 = (t1625 + origin[1]);
        t1629 = (t1626 + origin[2]);
        t1630 = (t1621 + t1627);
        t1631 = (t1622 + t1628);
        t1632 = (t1623 + t1629);
        t1633 = (t1618 + t1630);
        t1634 = (t1619 + t1631);
        t1635 = (t1620 + t1632);
        geometry_contact(
            v,
            w,
            "point",
            [t1633, t1634, t1635],
            None,
            Response {
                thickness: 0.20000000298023224_f32,
                friction: 1.0_f32,
                bounce: 1.5_f32,
                correction: 1.0_f32,
            },
            0,
        );
        t1636 = (t1299 * 2.0_f32);
        t1637 = (t1297 * 2.0_f32);
        t1638 = (t1295 * 2.0_f32);
        t1639 = (axis[0] * 4.800000190734863_f32);
        t1640 = (axis[1] * 4.800000190734863_f32);
        t1641 = (axis[2] * 4.800000190734863_f32);
        t1642 = (t1288 * 7.800000190734863_f32);
        t1643 = (t1289 * 7.800000190734863_f32);
        t1644 = (t1290 * 7.800000190734863_f32);
        t1645 = (origin[0] - t1642);
        t1646 = (origin[1] - t1643);
        t1647 = (origin[2] - t1644);
        t1648 = (t1639 + t1645);
        t1649 = (t1640 + t1646);
        t1650 = (t1641 + t1647);
        t1651 = (t1636 + t1648);
        t1652 = (t1637 + t1649);
        t1653 = (t1638 + t1650);
        geometry_contact(
            v,
            w,
            "point",
            [t1651, t1652, t1653],
            None,
            Response {
                thickness: 0.20000000298023224_f32,
                friction: 1.0_f32,
                bounce: 1.5_f32,
                correction: 1.0_f32,
            },
            0,
        );
        t1654 = (t1299 * 6.5_f32);
        t1655 = (t1297 * 6.5_f32);
        t1656 = (t1295 * 6.5_f32);
        t1657 = (axis[0] * 4.800000190734863_f32);
        t1658 = (axis[1] * 4.800000190734863_f32);
        t1659 = (axis[2] * 4.800000190734863_f32);
        t1660 = (t1288 * 7.800000190734863_f32);
        t1661 = (t1289 * 7.800000190734863_f32);
        t1662 = (t1290 * 7.800000190734863_f32);
        t1663 = (t1660 + origin[0]);
        t1664 = (t1661 + origin[1]);
        t1665 = (t1662 + origin[2]);
        t1666 = (t1663 - t1657);
        t1667 = (t1664 - t1658);
        t1668 = (t1665 - t1659);
        t1669 = (t1654 + t1666);
        t1670 = (t1655 + t1667);
        t1671 = (t1656 + t1668);
        geometry_contact(
            v,
            w,
            "point",
            [t1669, t1670, t1671],
            None,
            Response {
                thickness: 0.20000000298023224_f32,
                friction: 1.0_f32,
                bounce: 1.5_f32,
                correction: 1.0_f32,
            },
            0,
        );
        t1672 = (t1299 * 6.5_f32);
        t1673 = (t1297 * 6.5_f32);
        t1674 = (t1295 * 6.5_f32);
        t1675 = (axis[0] * 4.800000190734863_f32);
        t1676 = (axis[1] * 4.800000190734863_f32);
        t1677 = (axis[2] * 4.800000190734863_f32);
        t1678 = (t1288 * 7.800000190734863_f32);
        t1679 = (t1289 * 7.800000190734863_f32);
        t1680 = (t1290 * 7.800000190734863_f32);
        t1681 = (origin[0] - t1678);
        t1682 = (origin[1] - t1679);
        t1683 = (origin[2] - t1680);
        t1684 = (t1681 - t1675);
        t1685 = (t1682 - t1676);
        t1686 = (t1683 - t1677);
        t1687 = (t1672 + t1684);
        t1688 = (t1673 + t1685);
        t1689 = (t1674 + t1686);
        geometry_contact(
            v,
            w,
            "point",
            [t1687, t1688, t1689],
            None,
            Response {
                thickness: 0.20000000298023224_f32,
                friction: 1.0_f32,
                bounce: 1.5_f32,
                correction: 1.0_f32,
            },
            0,
        );
    }
    return;
}
fn kind_15(v: &mut Vehicle, w: &mut World, origin: V3, axis: V3, scratch: &mut V3) {
    let mut t1690: f32 = 0.0;
    let mut t1691: f32 = 0.0;
    let mut t1692: f32 = 0.0;
    let mut t1696: f32 = 0.0;
    let mut t1697: f32 = 0.0;
    let mut t1698: f32 = 0.0;
    let mut t1699: f32 = 0.0;
    let mut t1700: f32 = 0.0;
    let mut t1701: f32 = 0.0;
    let mut t1702: bool = false;
    let mut t1703: f32 = 0.0;
    let mut t1704: f32 = 0.0;
    let mut t1705: f32 = 0.0;
    let mut t1706: f32 = 0.0;
    let mut t1707: f32 = 0.0;
    let mut t1708: f32 = 0.0;
    let mut t1709: f32 = 0.0;
    let mut t1710: f32 = 0.0;
    let mut t1711: f32 = 0.0;
    let mut t1712: f32 = 0.0;
    let mut t1713: f32 = 0.0;
    let mut t1714: f32 = 0.0;
    let mut t1715: f32 = 0.0;
    let mut t1716: f32 = 0.0;
    let mut t1717: f32 = 0.0;
    let mut t1718: f32 = 0.0;
    let mut t1719: f32 = 0.0;
    let mut t1720: f32 = 0.0;
    let mut t1721: f32 = 0.0;
    let mut t1722: f32 = 0.0;
    let mut t1723: f32 = 0.0;
    let mut t1724: f32 = 0.0;
    let mut t1725: f32 = 0.0;
    let mut t1726: f32 = 0.0;
    let mut t1727: f32 = 0.0;
    let mut t1728: f32 = 0.0;
    let mut t1729: f32 = 0.0;
    let mut t1730: f32 = 0.0;
    let mut t1731: f32 = 0.0;
    let mut t1732: f32 = 0.0;
    let mut t1733: bool = false;
    let mut t1738: f32 = 0.0;
    let mut t1739: f32 = 0.0;
    let mut t1740: f32 = 0.0;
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
    let mut t1734: bool = false;
    let mut t1735: f32 = 0.0;
    let mut t1736: f32 = 0.0;
    let mut t1737: f32 = 0.0;
    t1690 = (v.state.vec(0x58)[0] - origin[0]);
    t1691 = (v.state.vec(0x58)[1] - origin[1]);
    t1692 = (v.state.vec(0x58)[2] - origin[2]);
    t1696 = (t1690 * t1690);
    t1697 = (t1692 * t1692);
    t1698 = (t1696 + t1697);
    t1699 = v.param(24);
    t1700 = (t1699 + 5.5_f32);
    t1701 = (t1700 * t1700);
    t1702 = !(t1701 > t1698);
    if t1702 {
    } else {
        scratch[0] = axis[0];
        scratch[1] = axis[1];
        scratch[2] = axis[2];
        t1703 = (axis[1] * 0.0_f32);
        t1704 = (axis[0] * 0.0_f32);
        t1705 = (axis[2] * 0.0_f32);
        t1706 = (axis[2] - t1703);
        t1707 = (t1703 - axis[0]);
        t1708 = (t1704 - t1705);
        t1709 = (t1706 * t1706);
        t1710 = (t1708 * t1708);
        t1711 = (t1710 + t1709);
        t1712 = (t1707 * t1707);
        t1713 = (t1711 + t1712);
        t1714 = sqrt(t1713);
        t1715 = (t1714 + 0.0010000000474974513_f32);
        t1716 = (t1706 / t1715);
        t1717 = (t1708 / t1715);
        t1718 = (t1707 / t1715);
        t1719 = (t1716 * axis[1]);
        t1720 = (t1717 * axis[0]);
        t1721 = (t1716 * axis[2]);
        t1722 = (t1720 - t1719);
        t1723 = (t1717 * axis[2]);
        t1724 = (t1718 * axis[1]);
        t1725 = (t1718 * axis[0]);
        t1726 = (t1724 - t1723);
        t1727 = (t1721 - t1725);
        t1728 = (t1691 * axis[1]);
        t1729 = (t1690 * axis[0]);
        t1730 = (t1692 * axis[2]);
        t1731 = (t1729 + t1728);
        t1732 = (t1731 + t1730);
        t1733 = !(t1732 > -3.0_f32);
        if t1733 {
        } else {
            t1734 = !(2.5_f32 > t1732);
            if t1734 {
            } else {
                t1735 = (t1726 + origin[0]);
                t1736 = (t1727 + origin[1]);
                t1737 = (t1722 + origin[2]);
                geometry_contact(
                    v,
                    w,
                    "line",
                    [t1735, t1736, t1737],
                    Some([axis[0], axis[1], axis[2]]),
                    Response {
                        thickness: 2.0_f32,
                        friction: 1.0_f32,
                        bounce: 1.5_f32,
                        correction: 1.0_f32,
                    },
                    0,
                );
            }
        }
        t1738 = (axis[0] * 2.5_f32);
        t1739 = (axis[1] * 2.5_f32);
        t1740 = (axis[2] * 2.5_f32);
        t1741 = (t1738 + origin[0]);
        t1742 = (t1739 + origin[1]);
        t1743 = (t1740 + origin[2]);
        t1744 = (t1726 + t1741);
        t1745 = (t1727 + t1742);
        t1746 = (t1722 + t1743);
        geometry_contact(
            v,
            w,
            "point",
            [t1744, t1745, t1746],
            None,
            Response {
                thickness: 2.0_f32,
                friction: 1.0_f32,
                bounce: 1.5_f32,
                correction: 1.0_f32,
            },
            0,
        );
        t1747 = (axis[0] * 3.0_f32);
        t1748 = (axis[1] * 3.0_f32);
        t1749 = (axis[2] * 3.0_f32);
        t1750 = (origin[0] - t1747);
        t1751 = (origin[1] - t1748);
        t1752 = (origin[2] - t1749);
        t1753 = (t1726 + t1750);
        t1754 = (t1727 + t1751);
        t1755 = (t1722 + t1752);
        geometry_contact(
            v,
            w,
            "point",
            [t1753, t1754, t1755],
            None,
            Response {
                thickness: 2.0_f32,
                friction: 1.0_f32,
                bounce: 1.5_f32,
                correction: 1.0_f32,
            },
            0,
        );
    }
    return;
}
fn kind_16(v: &mut Vehicle, w: &mut World, origin: V3, axis: V3, scratch: &mut V3) {
    let mut t1756: f32 = 0.0;
    let mut t1757: f32 = 0.0;
    let mut t1758: f32 = 0.0;
    let mut t1762: f32 = 0.0;
    let mut t1763: f32 = 0.0;
    let mut t1764: f32 = 0.0;
    let mut t1765: f32 = 0.0;
    let mut t1766: f32 = 0.0;
    let mut t1767: f32 = 0.0;
    let mut t1768: bool = false;
    let mut t1769: f32 = 0.0;
    let mut t1770: f32 = 0.0;
    let mut t1771: f32 = 0.0;
    let mut t1772: f32 = 0.0;
    let mut t1773: f32 = 0.0;
    let mut t1774: f32 = 0.0;
    let mut t1775: f32 = 0.0;
    let mut t1776: f32 = 0.0;
    let mut t1777: f32 = 0.0;
    let mut t1778: f32 = 0.0;
    let mut t1779: f32 = 0.0;
    let mut t1780: f32 = 0.0;
    let mut t1781: f32 = 0.0;
    let mut t1782: f32 = 0.0;
    let mut t1783: f32 = 0.0;
    let mut t1784: f32 = 0.0;
    let mut t1785: f32 = 0.0;
    let mut t1786: f32 = 0.0;
    let mut t1787: f32 = 0.0;
    let mut t1788: f32 = 0.0;
    let mut t1789: f32 = 0.0;
    let mut t1790: f32 = 0.0;
    let mut t1791: f32 = 0.0;
    let mut t1792: f32 = 0.0;
    let mut t1793: f32 = 0.0;
    let mut t1794: f32 = 0.0;
    let mut t1795: f32 = 0.0;
    let mut t1796: f32 = 0.0;
    let mut t1797: f32 = 0.0;
    let mut t1798: f32 = 0.0;
    let mut t1799: f32 = 0.0;
    let mut t1800: f32 = 0.0;
    let mut t1801: f32 = 0.0;
    let mut t1802: f32 = 0.0;
    let mut t1803: f32 = 0.0;
    let mut t1804: bool = false;
    let mut t1855: f32 = 0.0;
    let mut t1856: f32 = 0.0;
    let mut t1857: f32 = 0.0;
    let mut t1858: f32 = 0.0;
    let mut t1859: f32 = 0.0;
    let mut t1860: f32 = 0.0;
    let mut t1861: f32 = 0.0;
    let mut t1862: f32 = 0.0;
    let mut t1863: f32 = 0.0;
    let mut t1864: f32 = 0.0;
    let mut t1865: f32 = 0.0;
    let mut t1866: f32 = 0.0;
    let mut t1867: f32 = 0.0;
    let mut t1868: f32 = 0.0;
    let mut t1869: f32 = 0.0;
    let mut t1870: f32 = 0.0;
    let mut t1871: f32 = 0.0;
    let mut t1872: f32 = 0.0;
    let mut t1873: f32 = 0.0;
    let mut t1874: f32 = 0.0;
    let mut t1875: f32 = 0.0;
    let mut t1876: f32 = 0.0;
    let mut t1877: f32 = 0.0;
    let mut t1878: f32 = 0.0;
    let mut t1879: f32 = 0.0;
    let mut t1880: f32 = 0.0;
    let mut t1881: f32 = 0.0;
    let mut t1882: f32 = 0.0;
    let mut t1883: f32 = 0.0;
    let mut t1884: f32 = 0.0;
    let mut t1885: f32 = 0.0;
    let mut t1886: f32 = 0.0;
    let mut t1887: f32 = 0.0;
    let mut t1888: f32 = 0.0;
    let mut t1889: f32 = 0.0;
    let mut t1890: f32 = 0.0;
    let mut t1891: f32 = 0.0;
    let mut t1892: f32 = 0.0;
    let mut t1893: f32 = 0.0;
    let mut t1894: f32 = 0.0;
    let mut t1895: f32 = 0.0;
    let mut t1896: f32 = 0.0;
    let mut t1897: f32 = 0.0;
    let mut t1898: f32 = 0.0;
    let mut t1899: f32 = 0.0;
    let mut t1900: f32 = 0.0;
    let mut t1901: f32 = 0.0;
    let mut t1902: f32 = 0.0;
    let mut t1903: f32 = 0.0;
    let mut t1904: f32 = 0.0;
    let mut t1905: f32 = 0.0;
    let mut t1906: f32 = 0.0;
    let mut t1805: bool = false;
    let mut t1821: bool = false;
    let mut t1806: bool = false;
    let mut t1822: bool = false;
    let mut t1838: bool = false;
    let mut t1841: f32 = 0.0;
    let mut t1842: f32 = 0.0;
    let mut t1843: f32 = 0.0;
    let mut t1844: f32 = 0.0;
    let mut t1845: f32 = 0.0;
    let mut t1846: f32 = 0.0;
    let mut t1847: f32 = 0.0;
    let mut t1848: f32 = 0.0;
    let mut t1849: f32 = 0.0;
    let mut t1850: f32 = 0.0;
    let mut t1851: f32 = 0.0;
    let mut t1852: f32 = 0.0;
    let mut t1853: f32 = 0.0;
    let mut t1854: f32 = 0.0;
    let mut t1807: f32 = 0.0;
    let mut t1808: f32 = 0.0;
    let mut t1809: f32 = 0.0;
    let mut t1810: f32 = 0.0;
    let mut t1811: f32 = 0.0;
    let mut t1812: f32 = 0.0;
    let mut t1813: f32 = 0.0;
    let mut t1814: f32 = 0.0;
    let mut t1815: f32 = 0.0;
    let mut t1816: f32 = 0.0;
    let mut t1817: f32 = 0.0;
    let mut t1818: f32 = 0.0;
    let mut t1819: f32 = 0.0;
    let mut t1820: f32 = 0.0;
    let mut t1823: bool = false;
    let mut t1839: bool = false;
    let mut t1824: f32 = 0.0;
    let mut t1825: f32 = 0.0;
    let mut t1826: f32 = 0.0;
    let mut t1827: f32 = 0.0;
    let mut t1828: f32 = 0.0;
    let mut t1829: f32 = 0.0;
    let mut t1830: f32 = 0.0;
    let mut t1831: f32 = 0.0;
    let mut t1832: f32 = 0.0;
    let mut t1833: f32 = 0.0;
    let mut t1834: f32 = 0.0;
    let mut t1835: f32 = 0.0;
    let mut t1836: f32 = 0.0;
    let mut t1837: f32 = 0.0;
    let mut t1840: f32 = 0.0;
    t1756 = (v.state.vec(0x58)[0] - origin[0]);
    t1757 = (v.state.vec(0x58)[1] - origin[1]);
    t1758 = (v.state.vec(0x58)[2] - origin[2]);
    t1762 = (t1756 * t1756);
    t1763 = (t1758 * t1758);
    t1764 = (t1762 + t1763);
    t1765 = v.param(24);
    t1766 = (t1765 + 4.300000190734863_f32);
    t1767 = (t1766 * t1766);
    t1768 = !(t1767 > t1764);
    if t1768 {
    } else {
        scratch[0] = axis[0];
        scratch[1] = axis[1];
        scratch[2] = axis[2];
        t1769 = (axis[1] * 0.0_f32);
        t1770 = (axis[0] * 0.0_f32);
        t1771 = (axis[2] * 0.0_f32);
        t1772 = (axis[2] - t1769);
        t1773 = (t1769 - axis[0]);
        t1774 = (t1770 - t1771);
        t1775 = (t1772 * t1772);
        t1776 = (t1774 * t1774);
        t1777 = (t1776 + t1775);
        t1778 = (t1773 * t1773);
        t1779 = (t1777 + t1778);
        t1780 = sqrt(t1779);
        t1781 = (t1780 + 0.0010000000474974513_f32);
        t1782 = (t1772 / t1781);
        t1783 = (t1774 / t1781);
        t1784 = (t1773 / t1781);
        t1785 = (t1782 * axis[1]);
        t1786 = (t1782 * axis[2]);
        t1787 = (t1784 * axis[1]);
        t1788 = (t1783 * axis[0]);
        t1789 = (t1788 - t1785);
        t1790 = (t1784 * axis[0]);
        t1791 = (t1786 - t1790);
        t1792 = (t1783 * axis[2]);
        t1793 = (t1787 - t1792);
        t1794 = (t1757 * axis[1]);
        t1795 = (t1756 * t1782);
        t1796 = (t1757 * t1783);
        t1797 = (t1756 * axis[0]);
        t1798 = (t1796 + t1795);
        t1799 = (t1758 * axis[2]);
        t1800 = (t1797 + t1794);
        t1801 = (t1758 * t1784);
        t1802 = (t1798 + t1801);
        t1803 = (t1800 + t1799);
        t1804 = !(t1803 > -3.5999999046325684_f32);
        if t1804 {
            t1805 = !(t1802 > -1.100000023841858_f32);
            if t1805 {
            } else {
                t1806 = !(1.100000023841858_f32 > t1802);
                if t1806 {
                } else {
                    t1807 = (axis[0] * 3.5999999046325684_f32);
                    t1808 = (axis[1] * 3.5999999046325684_f32);
                    t1809 = (axis[2] * 3.5999999046325684_f32);
                    t1810 = (t1807 + origin[0]);
                    t1811 = (t1808 + origin[1]);
                    t1812 = (t1809 + origin[2]);
                    t1813 = v.param(104);
                    geometry_contact(
                        v,
                        w,
                        "line",
                        [t1810, t1811, t1812],
                        Some([t1782, t1783, t1784]),
                        Response {
                            thickness: 0.4000000059604645_f32,
                            friction: t1813,
                            bounce: 0.30000001192092896_f32,
                            correction: 0.029999999329447746_f32,
                        },
                        0,
                    );
                    t1814 = (axis[0] * 3.5999999046325684_f32);
                    t1815 = (axis[1] * 3.5999999046325684_f32);
                    t1816 = (axis[2] * 3.5999999046325684_f32);
                    t1817 = (origin[0] - t1814);
                    t1818 = (origin[1] - t1815);
                    t1819 = (origin[2] - t1816);
                    t1820 = v.param(104);
                    geometry_contact(
                        v,
                        w,
                        "line",
                        [t1817, t1818, t1819],
                        Some([t1782, t1783, t1784]),
                        Response {
                            thickness: 0.4000000059604645_f32,
                            friction: t1820,
                            bounce: 0.30000001192092896_f32,
                            correction: 0.029999999329447746_f32,
                        },
                        0,
                    );
                }
            }
        } else {
            t1821 = !(3.5999999046325684_f32 > t1803);
            if t1821 {
                t1822 = !(t1802 > -1.100000023841858_f32);
                if t1822 {
                } else {
                    t1823 = !(1.100000023841858_f32 > t1802);
                    if t1823 {
                    } else {
                        t1824 = (axis[0] * 3.5999999046325684_f32);
                        t1825 = (axis[1] * 3.5999999046325684_f32);
                        t1826 = (axis[2] * 3.5999999046325684_f32);
                        t1827 = (t1824 + origin[0]);
                        t1828 = (t1825 + origin[1]);
                        t1829 = (t1826 + origin[2]);
                        t1830 = v.param(104);
                        geometry_contact(
                            v,
                            w,
                            "line",
                            [t1827, t1828, t1829],
                            Some([t1782, t1783, t1784]),
                            Response {
                                thickness: 0.4000000059604645_f32,
                                friction: t1830,
                                bounce: 0.30000001192092896_f32,
                                correction: 0.029999999329447746_f32,
                            },
                            0,
                        );
                        t1831 = (axis[0] * 3.5999999046325684_f32);
                        t1832 = (axis[1] * 3.5999999046325684_f32);
                        t1833 = (axis[2] * 3.5999999046325684_f32);
                        t1834 = (origin[0] - t1831);
                        t1835 = (origin[1] - t1832);
                        t1836 = (origin[2] - t1833);
                        t1837 = v.param(104);
                        geometry_contact(
                            v,
                            w,
                            "line",
                            [t1834, t1835, t1836],
                            Some([t1782, t1783, t1784]),
                            Response {
                                thickness: 0.4000000059604645_f32,
                                friction: t1837,
                                bounce: 0.30000001192092896_f32,
                                correction: 0.029999999329447746_f32,
                            },
                            0,
                        );
                    }
                }
            } else {
                t1838 = !(t1802 > -1.100000023841858_f32);
                if t1838 {
                } else {
                    t1839 = !(1.100000023841858_f32 > t1802);
                    if t1839 {
                    } else {
                        t1840 = v.param(104);
                        geometry_contact(
                            v,
                            w,
                            "plane",
                            [origin[0], origin[1], origin[2]],
                            Some([t1793, t1791, t1789]),
                            Response {
                                thickness: 0.4000000059604645_f32,
                                friction: t1840,
                                bounce: 0.30000001192092896_f32,
                                correction: 0.029999999329447746_f32,
                            },
                            0,
                        );
                    }
                }
                t1841 = (t1782 * 1.100000023841858_f32);
                t1842 = (t1783 * 1.100000023841858_f32);
                t1843 = (t1784 * 1.100000023841858_f32);
                t1844 = (t1841 + origin[0]);
                t1845 = (t1842 + origin[1]);
                t1846 = (t1843 + origin[2]);
                t1847 = v.param(104);
                geometry_contact(
                    v,
                    w,
                    "line",
                    [t1844, t1845, t1846],
                    Some([axis[0], axis[1], axis[2]]),
                    Response {
                        thickness: 0.4000000059604645_f32,
                        friction: t1847,
                        bounce: 0.30000001192092896_f32,
                        correction: 0.029999999329447746_f32,
                    },
                    0,
                );
                t1848 = (t1782 * 1.100000023841858_f32);
                t1849 = (t1783 * 1.100000023841858_f32);
                t1850 = (t1784 * 1.100000023841858_f32);
                t1851 = (origin[0] - t1848);
                t1852 = (origin[1] - t1849);
                t1853 = (origin[2] - t1850);
                t1854 = v.param(104);
                geometry_contact(
                    v,
                    w,
                    "line",
                    [t1851, t1852, t1853],
                    Some([axis[0], axis[1], axis[2]]),
                    Response {
                        thickness: 0.4000000059604645_f32,
                        friction: t1854,
                        bounce: 0.30000001192092896_f32,
                        correction: 0.029999999329447746_f32,
                    },
                    0,
                );
            }
        }
        t1855 = (t1782 * 1.100000023841858_f32);
        t1856 = (t1783 * 1.100000023841858_f32);
        t1857 = (t1784 * 1.100000023841858_f32);
        t1858 = (axis[0] * 3.5999999046325684_f32);
        t1859 = (axis[1] * 3.5999999046325684_f32);
        t1860 = (axis[2] * 3.5999999046325684_f32);
        t1861 = (t1858 + origin[0]);
        t1862 = (t1859 + origin[1]);
        t1863 = (t1860 + origin[2]);
        t1864 = (t1855 + t1861);
        t1865 = (t1856 + t1862);
        t1866 = (t1857 + t1863);
        t1867 = v.param(104);
        geometry_contact(
            v,
            w,
            "point",
            [t1864, t1865, t1866],
            None,
            Response {
                thickness: 0.4000000059604645_f32,
                friction: t1867,
                bounce: 0.30000001192092896_f32,
                correction: 0.029999999329447746_f32,
            },
            0,
        );
        t1868 = (t1782 * 1.100000023841858_f32);
        t1869 = (t1783 * 1.100000023841858_f32);
        t1870 = (t1784 * 1.100000023841858_f32);
        t1871 = (axis[0] * 3.5999999046325684_f32);
        t1872 = (axis[1] * 3.5999999046325684_f32);
        t1873 = (axis[2] * 3.5999999046325684_f32);
        t1874 = (t1871 + origin[0]);
        t1875 = (t1872 + origin[1]);
        t1876 = (t1873 + origin[2]);
        t1877 = (t1874 - t1868);
        t1878 = (t1875 - t1869);
        t1879 = (t1876 - t1870);
        t1880 = v.param(104);
        geometry_contact(
            v,
            w,
            "point",
            [t1877, t1878, t1879],
            None,
            Response {
                thickness: 0.4000000059604645_f32,
                friction: t1880,
                bounce: 0.30000001192092896_f32,
                correction: 0.029999999329447746_f32,
            },
            0,
        );
        t1881 = (t1782 * 1.100000023841858_f32);
        t1882 = (t1783 * 1.100000023841858_f32);
        t1883 = (t1784 * 1.100000023841858_f32);
        t1884 = (axis[0] * 3.5999999046325684_f32);
        t1885 = (axis[1] * 3.5999999046325684_f32);
        t1886 = (axis[2] * 3.5999999046325684_f32);
        t1887 = (origin[0] - t1884);
        t1888 = (origin[1] - t1885);
        t1889 = (origin[2] - t1886);
        t1890 = (t1881 + t1887);
        t1891 = (t1882 + t1888);
        t1892 = (t1883 + t1889);
        t1893 = v.param(104);
        geometry_contact(
            v,
            w,
            "point",
            [t1890, t1891, t1892],
            None,
            Response {
                thickness: 0.4000000059604645_f32,
                friction: t1893,
                bounce: 0.30000001192092896_f32,
                correction: 0.029999999329447746_f32,
            },
            0,
        );
        t1894 = (t1782 * 1.100000023841858_f32);
        t1895 = (t1783 * 1.100000023841858_f32);
        t1896 = (t1784 * 1.100000023841858_f32);
        t1897 = (axis[0] * 3.5999999046325684_f32);
        t1898 = (axis[1] * 3.5999999046325684_f32);
        t1899 = (axis[2] * 3.5999999046325684_f32);
        t1900 = (origin[0] - t1897);
        t1901 = (origin[1] - t1898);
        t1902 = (origin[2] - t1899);
        t1903 = (t1900 - t1894);
        t1904 = (t1901 - t1895);
        t1905 = (t1902 - t1896);
        t1906 = v.param(104);
        geometry_contact(
            v,
            w,
            "point",
            [t1903, t1904, t1905],
            None,
            Response {
                thickness: 0.4000000059604645_f32,
                friction: t1906,
                bounce: 0.30000001192092896_f32,
                correction: 0.029999999329447746_f32,
            },
            0,
        );
    }
    return;
}
fn kind_17(v: &mut Vehicle, w: &mut World, origin: V3, axis: V3, scratch: &mut V3) {
    let mut t1907: f32 = 0.0;
    let mut t1908: f32 = 0.0;
    let mut t1909: f32 = 0.0;
    let mut t1913: f32 = 0.0;
    let mut t1914: f32 = 0.0;
    let mut t1915: f32 = 0.0;
    let mut t1916: f32 = 0.0;
    let mut t1917: f32 = 0.0;
    let mut t1918: f32 = 0.0;
    let mut t1919: bool = false;
    let mut t1920: f32 = 0.0;
    let mut t1921: f32 = 0.0;
    let mut t1922: f32 = 0.0;
    let mut t1923: f32 = 0.0;
    let mut t1924: f32 = 0.0;
    let mut t1925: f32 = 0.0;
    let mut t1926: f32 = 0.0;
    let mut t1927: f32 = 0.0;
    let mut t1928: f32 = 0.0;
    let mut t1929: f32 = 0.0;
    let mut t1930: f32 = 0.0;
    let mut t1931: f32 = 0.0;
    let mut t1932: f32 = 0.0;
    let mut t1933: f32 = 0.0;
    let mut t1934: f32 = 0.0;
    let mut t1935: f32 = 0.0;
    let mut t1936: f32 = 0.0;
    let mut t1937: f32 = 0.0;
    let mut t1938: f32 = 0.0;
    let mut t1939: f32 = 0.0;
    let mut t1940: f32 = 0.0;
    let mut t1941: f32 = 0.0;
    let mut t1942: f32 = 0.0;
    let mut t1943: f32 = 0.0;
    let mut t1944: f32 = 0.0;
    let mut t1945: f32 = 0.0;
    let mut t1946: f32 = 0.0;
    let mut t1947: f32 = 0.0;
    let mut t1948: f32 = 0.0;
    let mut t1949: f32 = 0.0;
    let mut t1950: f32 = 0.0;
    let mut t1951: f32 = 0.0;
    let mut t1952: f32 = 0.0;
    let mut t1953: f32 = 0.0;
    let mut t1954: f32 = 0.0;
    let mut t1955: f32 = 0.0;
    let mut t1956: f32 = 0.0;
    let mut t1957: f32 = 0.0;
    let mut t1958: f32 = 0.0;
    let mut t1959: f32 = 0.0;
    let mut t1960: bool = false;
    let mut t1961: bool = false;
    let mut t3073: f32 = 0.0;
    let mut t3074: f32 = 0.0;
    let mut t3075: f32 = 0.0;
    let mut t3076: f32 = 0.0;
    let mut t3077: f32 = 0.0;
    let mut t3078: f32 = 0.0;
    let mut t3079: f32 = 0.0;
    let mut t3080: f32 = 0.0;
    let mut t3081: f32 = 0.0;
    let mut t3082: f32 = 0.0;
    let mut t3083: f32 = 0.0;
    let mut t3084: f32 = 0.0;
    let mut t3085: f32 = 0.0;
    let mut t3086: f32 = 0.0;
    let mut t3087: f32 = 0.0;
    let mut t3088: f32 = 0.0;
    let mut t3089: f32 = 0.0;
    let mut t3090: f32 = 0.0;
    let mut t3091: f32 = 0.0;
    let mut t3092: f32 = 0.0;
    let mut t3093: f32 = 0.0;
    let mut t3094: f32 = 0.0;
    let mut t3095: f32 = 0.0;
    let mut t3096: f32 = 0.0;
    let mut t3097: f32 = 0.0;
    let mut t3098: f32 = 0.0;
    let mut t3099: f32 = 0.0;
    let mut t3100: f32 = 0.0;
    let mut t3101: f32 = 0.0;
    let mut t3102: f32 = 0.0;
    let mut t3103: f32 = 0.0;
    let mut t3104: f32 = 0.0;
    let mut t3105: f32 = 0.0;
    let mut t3106: f32 = 0.0;
    let mut t3107: f32 = 0.0;
    let mut t3108: f32 = 0.0;
    let mut t1962: bool = false;
    let mut t2962: f32 = 0.0;
    let mut t2963: f32 = 0.0;
    let mut t2964: f32 = 0.0;
    let mut t2965: f32 = 0.0;
    let mut t2966: f32 = 0.0;
    let mut t2967: f32 = 0.0;
    let mut t2968: f32 = 0.0;
    let mut t2969: f32 = 0.0;
    let mut t2970: f32 = 0.0;
    let mut t2971: bool = false;
    let mut t2992: f32 = 0.0;
    let mut t2993: f32 = 0.0;
    let mut t2994: f32 = 0.0;
    let mut t2995: bool = false;
    let mut t3011: f32 = 0.0;
    let mut t3012: f32 = 0.0;
    let mut t3013: f32 = 0.0;
    let mut t3014: f32 = 0.0;
    let mut t3015: f32 = 0.0;
    let mut t3016: f32 = 0.0;
    let mut t3017: f32 = 0.0;
    let mut t3018: f32 = 0.0;
    let mut t3019: f32 = 0.0;
    let mut t3020: f32 = 0.0;
    let mut t3021: f32 = 0.0;
    let mut t3022: f32 = 0.0;
    let mut t3023: f32 = 0.0;
    let mut t3024: f32 = 0.0;
    let mut t3025: f32 = 0.0;
    let mut t3026: f32 = 0.0;
    let mut t3027: f32 = 0.0;
    let mut t3028: f32 = 0.0;
    let mut t3029: f32 = 0.0;
    let mut t3030: f32 = 0.0;
    let mut t3031: f32 = 0.0;
    let mut t3032: f32 = 0.0;
    let mut t3033: f32 = 0.0;
    let mut t3034: f32 = 0.0;
    let mut t3035: f32 = 0.0;
    let mut t3036: f32 = 0.0;
    let mut t3037: f32 = 0.0;
    let mut t3038: f32 = 0.0;
    let mut t3039: f32 = 0.0;
    let mut t3040: f32 = 0.0;
    let mut t3041: f32 = 0.0;
    let mut t3042: f32 = 0.0;
    let mut t3043: f32 = 0.0;
    let mut t3044: f32 = 0.0;
    let mut t3045: f32 = 0.0;
    let mut t3046: f32 = 0.0;
    let mut t3047: f32 = 0.0;
    let mut t3048: f32 = 0.0;
    let mut t3049: f32 = 0.0;
    let mut t3050: f32 = 0.0;
    let mut t3051: f32 = 0.0;
    let mut t3052: f32 = 0.0;
    let mut t3053: f32 = 0.0;
    let mut t3054: f32 = 0.0;
    let mut t3055: f32 = 0.0;
    let mut t3056: f32 = 0.0;
    let mut t3057: f32 = 0.0;
    let mut t3058: f32 = 0.0;
    let mut t3059: f32 = 0.0;
    let mut t3060: f32 = 0.0;
    let mut t3061: f32 = 0.0;
    let mut t3062: f32 = 0.0;
    let mut t3063: f32 = 0.0;
    let mut t3064: f32 = 0.0;
    let mut t1963: bool = false;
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
    let mut t2664: bool = false;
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
    let mut t2724: bool = false;
    let mut t2918: f32 = 0.0;
    let mut t2919: f32 = 0.0;
    let mut t2920: f32 = 0.0;
    let mut t2921: f32 = 0.0;
    let mut t2922: f32 = 0.0;
    let mut t2923: f32 = 0.0;
    let mut t2924: f32 = 0.0;
    let mut t2925: f32 = 0.0;
    let mut t2926: f32 = 0.0;
    let mut t2927: f32 = 0.0;
    let mut t2928: f32 = 0.0;
    let mut t2929: f32 = 0.0;
    let mut t2930: f32 = 0.0;
    let mut t2931: f32 = 0.0;
    let mut t2932: f32 = 0.0;
    let mut t2933: f32 = 0.0;
    let mut t2934: f32 = 0.0;
    let mut t2935: f32 = 0.0;
    let mut t2936: f32 = 0.0;
    let mut t2937: f32 = 0.0;
    let mut t2938: f32 = 0.0;
    let mut t2939: f32 = 0.0;
    let mut t2940: f32 = 0.0;
    let mut t2941: f32 = 0.0;
    let mut t2942: f32 = 0.0;
    let mut t2943: f32 = 0.0;
    let mut t2944: f32 = 0.0;
    let mut t2945: f32 = 0.0;
    let mut t2946: f32 = 0.0;
    let mut t2947: f32 = 0.0;
    let mut t2948: f32 = 0.0;
    let mut t2949: f32 = 0.0;
    let mut t2950: f32 = 0.0;
    let mut t2951: f32 = 0.0;
    let mut t2952: f32 = 0.0;
    let mut t2953: f32 = 0.0;
    let mut t2972: bool = false;
    let mut t2996: f32 = 0.0;
    let mut t2997: f32 = 0.0;
    let mut t2998: f32 = 0.0;
    let mut t2999: f32 = 0.0;
    let mut t3000: f32 = 0.0;
    let mut t3001: f32 = 0.0;
    let mut t3002: f32 = 0.0;
    let mut t3003: f32 = 0.0;
    let mut t3004: f32 = 0.0;
    let mut t3005: f32 = 0.0;
    let mut t3006: f32 = 0.0;
    let mut t3007: f32 = 0.0;
    let mut t1964: bool = false;
    let mut t2436: bool = false;
    let mut t2445: bool = false;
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
    let mut t2665: bool = false;
    let mut t2725: bool = false;
    let mut t2854: f32 = 0.0;
    let mut t2855: f32 = 0.0;
    let mut t2856: f32 = 0.0;
    let mut t2857: f32 = 0.0;
    let mut t2858: f32 = 0.0;
    let mut t2859: f32 = 0.0;
    let mut t2860: f32 = 0.0;
    let mut t2861: f32 = 0.0;
    let mut t2862: f32 = 0.0;
    let mut t2863: f32 = 0.0;
    let mut t2864: f32 = 0.0;
    let mut t2865: f32 = 0.0;
    let mut t2866: f32 = 0.0;
    let mut t2867: f32 = 0.0;
    let mut t2868: f32 = 0.0;
    let mut t2869: f32 = 0.0;
    let mut t2870: f32 = 0.0;
    let mut t2871: f32 = 0.0;
    let mut t2872: f32 = 0.0;
    let mut t2873: f32 = 0.0;
    let mut t2874: f32 = 0.0;
    let mut t2875: f32 = 0.0;
    let mut t2876: f32 = 0.0;
    let mut t2877: f32 = 0.0;
    let mut t2878: f32 = 0.0;
    let mut t2879: f32 = 0.0;
    let mut t2880: f32 = 0.0;
    let mut t2881: f32 = 0.0;
    let mut t2882: f32 = 0.0;
    let mut t2883: f32 = 0.0;
    let mut t2884: f32 = 0.0;
    let mut t2885: f32 = 0.0;
    let mut t2886: f32 = 0.0;
    let mut t2887: f32 = 0.0;
    let mut t2888: f32 = 0.0;
    let mut t2889: f32 = 0.0;
    let mut t2890: f32 = 0.0;
    let mut t2891: bool = false;
    let mut t2973: f32 = 0.0;
    let mut t2974: f32 = 0.0;
    let mut t2975: f32 = 0.0;
    let mut t2976: f32 = 0.0;
    let mut t2977: f32 = 0.0;
    let mut t2978: f32 = 0.0;
    let mut t2979: f32 = 0.0;
    let mut t2980: f32 = 0.0;
    let mut t2981: f32 = 0.0;
    let mut t2982: f32 = 0.0;
    let mut t2983: f32 = 0.0;
    let mut t2984: f32 = 0.0;
    let mut t2985: f32 = 0.0;
    let mut t1965: bool = false;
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
    let mut t2134: bool = false;
    let mut t2171: f32 = 0.0;
    let mut t2172: f32 = 0.0;
    let mut t2173: f32 = 0.0;
    let mut t2174: f32 = 0.0;
    let mut t2175: f32 = 0.0;
    let mut t2176: f32 = 0.0;
    let mut t2177: f32 = 0.0;
    let mut t2178: f32 = 0.0;
    let mut t2179: f32 = 0.0;
    let mut t2180: f32 = 0.0;
    let mut t2181: f32 = 0.0;
    let mut t2182: f32 = 0.0;
    let mut t2183: f32 = 0.0;
    let mut t2184: f32 = 0.0;
    let mut t2185: f32 = 0.0;
    let mut t2186: f32 = 0.0;
    let mut t2187: f32 = 0.0;
    let mut t2188: f32 = 0.0;
    let mut t2189: f32 = 0.0;
    let mut t2190: f32 = 0.0;
    let mut t2191: f32 = 0.0;
    let mut t2192: f32 = 0.0;
    let mut t2193: f32 = 0.0;
    let mut t2194: f32 = 0.0;
    let mut t2195: bool = false;
    let mut t2391: f32 = 0.0;
    let mut t2392: f32 = 0.0;
    let mut t2393: f32 = 0.0;
    let mut t2394: f32 = 0.0;
    let mut t2395: f32 = 0.0;
    let mut t2396: f32 = 0.0;
    let mut t2397: f32 = 0.0;
    let mut t2398: f32 = 0.0;
    let mut t2399: f32 = 0.0;
    let mut t2400: f32 = 0.0;
    let mut t2401: f32 = 0.0;
    let mut t2402: f32 = 0.0;
    let mut t2403: f32 = 0.0;
    let mut t2404: f32 = 0.0;
    let mut t2405: f32 = 0.0;
    let mut t2406: f32 = 0.0;
    let mut t2407: f32 = 0.0;
    let mut t2408: f32 = 0.0;
    let mut t2409: f32 = 0.0;
    let mut t2410: f32 = 0.0;
    let mut t2411: f32 = 0.0;
    let mut t2412: f32 = 0.0;
    let mut t2413: f32 = 0.0;
    let mut t2414: f32 = 0.0;
    let mut t2415: f32 = 0.0;
    let mut t2416: f32 = 0.0;
    let mut t2417: f32 = 0.0;
    let mut t2418: f32 = 0.0;
    let mut t2419: f32 = 0.0;
    let mut t2420: f32 = 0.0;
    let mut t2421: f32 = 0.0;
    let mut t2422: f32 = 0.0;
    let mut t2423: f32 = 0.0;
    let mut t2424: f32 = 0.0;
    let mut t2425: f32 = 0.0;
    let mut t2426: f32 = 0.0;
    let mut t2427: f32 = 0.0;
    let mut t2437: bool = false;
    let mut t2446: bool = false;
    let mut t2509: bool = false;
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
    let mut t2726: bool = false;
    let mut t2777: f32 = 0.0;
    let mut t2778: bool = false;
    let mut t2892: f32 = 0.0;
    let mut t2893: f32 = 0.0;
    let mut t2894: f32 = 0.0;
    let mut t2895: f32 = 0.0;
    let mut t2896: f32 = 0.0;
    let mut t2897: f32 = 0.0;
    let mut t2898: f32 = 0.0;
    let mut t2899: f32 = 0.0;
    let mut t2900: f32 = 0.0;
    let mut t2901: f32 = 0.0;
    let mut t2902: f32 = 0.0;
    let mut t2903: f32 = 0.0;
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
    let mut t2011: bool = false;
    let mut t2032: f32 = 0.0;
    let mut t2033: f32 = 0.0;
    let mut t2034: f32 = 0.0;
    let mut t2035: bool = false;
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
    let mut t2135: bool = false;
    let mut t2196: f32 = 0.0;
    let mut t2197: bool = false;
    let mut t2326: f32 = 0.0;
    let mut t2327: f32 = 0.0;
    let mut t2328: f32 = 0.0;
    let mut t2329: f32 = 0.0;
    let mut t2330: f32 = 0.0;
    let mut t2331: f32 = 0.0;
    let mut t2332: f32 = 0.0;
    let mut t2333: f32 = 0.0;
    let mut t2334: f32 = 0.0;
    let mut t2335: f32 = 0.0;
    let mut t2336: f32 = 0.0;
    let mut t2337: f32 = 0.0;
    let mut t2338: f32 = 0.0;
    let mut t2339: f32 = 0.0;
    let mut t2340: f32 = 0.0;
    let mut t2341: f32 = 0.0;
    let mut t2342: f32 = 0.0;
    let mut t2343: f32 = 0.0;
    let mut t2344: f32 = 0.0;
    let mut t2345: f32 = 0.0;
    let mut t2346: f32 = 0.0;
    let mut t2347: f32 = 0.0;
    let mut t2348: f32 = 0.0;
    let mut t2349: f32 = 0.0;
    let mut t2350: f32 = 0.0;
    let mut t2351: f32 = 0.0;
    let mut t2352: f32 = 0.0;
    let mut t2353: f32 = 0.0;
    let mut t2354: f32 = 0.0;
    let mut t2355: f32 = 0.0;
    let mut t2356: f32 = 0.0;
    let mut t2357: f32 = 0.0;
    let mut t2358: f32 = 0.0;
    let mut t2359: f32 = 0.0;
    let mut t2360: f32 = 0.0;
    let mut t2361: f32 = 0.0;
    let mut t2362: f32 = 0.0;
    let mut t2363: f32 = 0.0;
    let mut t2364: bool = false;
    let mut t2438: f32 = 0.0;
    let mut t2439: f32 = 0.0;
    let mut t2440: f32 = 0.0;
    let mut t2441: f32 = 0.0;
    let mut t2442: f32 = 0.0;
    let mut t2443: f32 = 0.0;
    let mut t2444: f32 = 0.0;
    let mut t2447: bool = false;
    let mut t2461: f32 = 0.0;
    let mut t2462: f32 = 0.0;
    let mut t2463: f32 = 0.0;
    let mut t2464: f32 = 0.0;
    let mut t2465: f32 = 0.0;
    let mut t2466: f32 = 0.0;
    let mut t2467: f32 = 0.0;
    let mut t2468: f32 = 0.0;
    let mut t2469: f32 = 0.0;
    let mut t2470: f32 = 0.0;
    let mut t2471: f32 = 0.0;
    let mut t2472: f32 = 0.0;
    let mut t2473: f32 = 0.0;
    let mut t2474: f32 = 0.0;
    let mut t2475: f32 = 0.0;
    let mut t2476: f32 = 0.0;
    let mut t2477: f32 = 0.0;
    let mut t2478: f32 = 0.0;
    let mut t2479: f32 = 0.0;
    let mut t2480: f32 = 0.0;
    let mut t2481: f32 = 0.0;
    let mut t2482: f32 = 0.0;
    let mut t2483: f32 = 0.0;
    let mut t2484: f32 = 0.0;
    let mut t2485: f32 = 0.0;
    let mut t2486: f32 = 0.0;
    let mut t2487: f32 = 0.0;
    let mut t2488: f32 = 0.0;
    let mut t2489: f32 = 0.0;
    let mut t2490: f32 = 0.0;
    let mut t2491: f32 = 0.0;
    let mut t2492: f32 = 0.0;
    let mut t2493: f32 = 0.0;
    let mut t2494: f32 = 0.0;
    let mut t2495: f32 = 0.0;
    let mut t2496: f32 = 0.0;
    let mut t2497: f32 = 0.0;
    let mut t2498: f32 = 0.0;
    let mut t2499: f32 = 0.0;
    let mut t2500: f32 = 0.0;
    let mut t2501: f32 = 0.0;
    let mut t2502: f32 = 0.0;
    let mut t2503: f32 = 0.0;
    let mut t2504: f32 = 0.0;
    let mut t2505: f32 = 0.0;
    let mut t2506: f32 = 0.0;
    let mut t2507: f32 = 0.0;
    let mut t2508: f32 = 0.0;
    let mut t2510: bool = false;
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
    let mut t2727: bool = false;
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
    let mut t2779: bool = false;
    let mut t2830: f32 = 0.0;
    let mut t2831: f32 = 0.0;
    let mut t2832: f32 = 0.0;
    let mut t2833: f32 = 0.0;
    let mut t2834: f32 = 0.0;
    let mut t2835: f32 = 0.0;
    let mut t2836: f32 = 0.0;
    let mut t2837: f32 = 0.0;
    let mut t2838: f32 = 0.0;
    let mut t2839: f32 = 0.0;
    let mut t2840: f32 = 0.0;
    let mut t2841: f32 = 0.0;
    let mut t2012: bool = false;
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
    let mut t2198: bool = false;
    let mut t2249: f32 = 0.0;
    let mut t2250: bool = false;
    let mut t2365: f32 = 0.0;
    let mut t2366: f32 = 0.0;
    let mut t2367: f32 = 0.0;
    let mut t2368: f32 = 0.0;
    let mut t2369: f32 = 0.0;
    let mut t2370: f32 = 0.0;
    let mut t2371: f32 = 0.0;
    let mut t2372: f32 = 0.0;
    let mut t2373: f32 = 0.0;
    let mut t2374: f32 = 0.0;
    let mut t2375: f32 = 0.0;
    let mut t2376: f32 = 0.0;
    let mut t2448: bool = false;
    let mut t2511: bool = false;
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
    let mut t2728: bool = false;
    let mut t2780: bool = false;
    let mut t2800: f32 = 0.0;
    let mut t2801: f32 = 0.0;
    let mut t2802: f32 = 0.0;
    let mut t2803: f32 = 0.0;
    let mut t2804: f32 = 0.0;
    let mut t2805: f32 = 0.0;
    let mut t2806: f32 = 0.0;
    let mut t2807: f32 = 0.0;
    let mut t2808: f32 = 0.0;
    let mut t2809: f32 = 0.0;
    let mut t2810: f32 = 0.0;
    let mut t2811: f32 = 0.0;
    let mut t2812: f32 = 0.0;
    let mut t2813: f32 = 0.0;
    let mut t2814: f32 = 0.0;
    let mut t2815: f32 = 0.0;
    let mut t2816: f32 = 0.0;
    let mut t2817: f32 = 0.0;
    let mut t2818: f32 = 0.0;
    let mut t2819: f32 = 0.0;
    let mut t2820: f32 = 0.0;
    let mut t2821: f32 = 0.0;
    let mut t2822: f32 = 0.0;
    let mut t2823: f32 = 0.0;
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
    let mut t2199: bool = false;
    let mut t2219: f32 = 0.0;
    let mut t2220: f32 = 0.0;
    let mut t2221: f32 = 0.0;
    let mut t2222: f32 = 0.0;
    let mut t2223: f32 = 0.0;
    let mut t2224: f32 = 0.0;
    let mut t2225: f32 = 0.0;
    let mut t2226: f32 = 0.0;
    let mut t2227: f32 = 0.0;
    let mut t2228: f32 = 0.0;
    let mut t2229: f32 = 0.0;
    let mut t2230: f32 = 0.0;
    let mut t2231: f32 = 0.0;
    let mut t2232: f32 = 0.0;
    let mut t2233: f32 = 0.0;
    let mut t2234: f32 = 0.0;
    let mut t2235: f32 = 0.0;
    let mut t2236: f32 = 0.0;
    let mut t2237: f32 = 0.0;
    let mut t2238: f32 = 0.0;
    let mut t2239: f32 = 0.0;
    let mut t2240: f32 = 0.0;
    let mut t2241: f32 = 0.0;
    let mut t2242: f32 = 0.0;
    let mut t2251: bool = false;
    let mut t2302: f32 = 0.0;
    let mut t2303: f32 = 0.0;
    let mut t2304: f32 = 0.0;
    let mut t2305: f32 = 0.0;
    let mut t2306: f32 = 0.0;
    let mut t2307: f32 = 0.0;
    let mut t2308: f32 = 0.0;
    let mut t2309: f32 = 0.0;
    let mut t2310: f32 = 0.0;
    let mut t2311: f32 = 0.0;
    let mut t2312: f32 = 0.0;
    let mut t2313: f32 = 0.0;
    let mut t2449: f32 = 0.0;
    let mut t2450: f32 = 0.0;
    let mut t2451: f32 = 0.0;
    let mut t2452: f32 = 0.0;
    let mut t2453: f32 = 0.0;
    let mut t2454: f32 = 0.0;
    let mut t2455: f32 = 0.0;
    let mut t2456: f32 = 0.0;
    let mut t2457: f32 = 0.0;
    let mut t2458: f32 = 0.0;
    let mut t2459: f32 = 0.0;
    let mut t2460: f32 = 0.0;
    let mut t2512: bool = false;
    let mut t2729: f32 = 0.0;
    let mut t2730: f32 = 0.0;
    let mut t2731: f32 = 0.0;
    let mut t2732: f32 = 0.0;
    let mut t2733: f32 = 0.0;
    let mut t2734: f32 = 0.0;
    let mut t2781: bool = false;
    let mut t2200: bool = false;
    let mut t2252: bool = false;
    let mut t2272: f32 = 0.0;
    let mut t2273: f32 = 0.0;
    let mut t2274: f32 = 0.0;
    let mut t2275: f32 = 0.0;
    let mut t2276: f32 = 0.0;
    let mut t2277: f32 = 0.0;
    let mut t2278: f32 = 0.0;
    let mut t2279: f32 = 0.0;
    let mut t2280: f32 = 0.0;
    let mut t2281: f32 = 0.0;
    let mut t2282: f32 = 0.0;
    let mut t2283: f32 = 0.0;
    let mut t2284: f32 = 0.0;
    let mut t2285: f32 = 0.0;
    let mut t2286: f32 = 0.0;
    let mut t2287: f32 = 0.0;
    let mut t2288: f32 = 0.0;
    let mut t2289: f32 = 0.0;
    let mut t2290: f32 = 0.0;
    let mut t2291: f32 = 0.0;
    let mut t2292: f32 = 0.0;
    let mut t2293: f32 = 0.0;
    let mut t2294: f32 = 0.0;
    let mut t2295: f32 = 0.0;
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
    let mut t2782: f32 = 0.0;
    let mut t2783: f32 = 0.0;
    let mut t2784: f32 = 0.0;
    let mut t2785: f32 = 0.0;
    let mut t2786: f32 = 0.0;
    let mut t2787: f32 = 0.0;
    let mut t2201: f32 = 0.0;
    let mut t2202: f32 = 0.0;
    let mut t2203: f32 = 0.0;
    let mut t2204: f32 = 0.0;
    let mut t2205: f32 = 0.0;
    let mut t2206: f32 = 0.0;
    let mut t2253: bool = false;
    let mut t2254: f32 = 0.0;
    let mut t2255: f32 = 0.0;
    let mut t2256: f32 = 0.0;
    let mut t2257: f32 = 0.0;
    let mut t2258: f32 = 0.0;
    let mut t2259: f32 = 0.0;
    t1907 = (v.state.vec(0x58)[0] - origin[0]);
    t1908 = (v.state.vec(0x58)[1] - origin[1]);
    t1909 = (v.state.vec(0x58)[2] - origin[2]);
    t1913 = (t1907 * t1907);
    t1914 = (t1909 * t1909);
    t1915 = (t1913 + t1914);
    t1916 = v.param(24);
    t1917 = (t1916 + 21.0_f32);
    t1918 = (t1917 * t1917);
    t1919 = !(t1918 > t1915);
    if t1919 {
    } else {
        scratch[0] = axis[0];
        scratch[1] = axis[1];
        scratch[2] = axis[2];
        t1920 = (axis[1] * 0.0_f32);
        t1921 = (axis[0] * 0.0_f32);
        t1922 = (axis[2] * 0.0_f32);
        t1923 = (axis[2] - t1920);
        t1924 = (t1920 - axis[0]);
        t1925 = (t1921 - t1922);
        t1926 = (t1923 * t1923);
        t1927 = (t1925 * t1925);
        t1928 = (t1927 + t1926);
        t1929 = (t1924 * t1924);
        t1930 = (t1928 + t1929);
        t1931 = sqrt(t1930);
        t1932 = (t1931 + 0.0010000000474974513_f32);
        t1933 = (t1923 / t1932);
        t1934 = (t1925 / t1932);
        t1935 = (t1924 / t1932);
        t1936 = (t1933 * axis[1]);
        t1937 = (t1933 * axis[2]);
        t1938 = (t1935 * axis[1]);
        t1939 = (t1934 * axis[0]);
        t1940 = (t1939 - t1936);
        t1941 = (t1935 * axis[0]);
        t1942 = (t1937 - t1941);
        t1943 = (t1934 * axis[2]);
        t1944 = (t1938 - t1943);
        t1945 = (t1908 * t1934);
        t1946 = (t1908 * t1942);
        t1947 = (t1907 * t1933);
        t1948 = (t1945 + t1947);
        t1949 = (t1909 * t1935);
        t1950 = (t1948 + t1949);
        t1951 = (t1907 * t1944);
        t1952 = (t1946 + t1951);
        t1953 = (t1909 * t1940);
        t1954 = (t1908 * axis[1]);
        t1955 = (t1952 + t1953);
        t1956 = (t1909 * axis[2]);
        t1957 = (t1907 * axis[0]);
        t1958 = (t1957 + t1954);
        t1959 = (t1958 + t1956);
        t1960 = !(t1959 > 20.0_f32);
        if t1960 {
            t1961 = !(t1959 > 9.0_f32);
            if t1961 {
                t1962 = !(t1959 > 7.0_f32);
                if t1962 {
                    t1963 = !(t1959 > -7.0_f32);
                    if t1963 {
                        t1964 = !(t1959 > -9.0_f32);
                        if t1964 {
                            t1965 = !(t1959 > -20.0_f32);
                            if t1965 {
                                t1966 = (t1944 * 0.44999998807907104_f32);
                                t1967 = (t1942 * 0.44999998807907104_f32);
                                t1968 = (t1940 * 0.44999998807907104_f32);
                                t1969 = (axis[0] * 20.0_f32);
                                t1970 = (axis[1] * 20.0_f32);
                                t1971 = (axis[2] * 20.0_f32);
                                t1972 = (t1933 * 6.0_f32);
                                t1973 = (t1934 * 6.0_f32);
                                t1974 = (t1935 * 6.0_f32);
                                t1975 = (origin[0] - t1972);
                                t1976 = (origin[1] - t1973);
                                t1977 = (origin[2] - t1974);
                                t1978 = (t1975 - t1969);
                                t1979 = (t1976 - t1970);
                                t1980 = (t1977 - t1971);
                                t1981 = (t1978 - t1966);
                                t1982 = (t1979 - t1967);
                                t1983 = (t1980 - t1968);
                                geometry_contact(
                                    v,
                                    w,
                                    "point",
                                    [t1981, t1982, t1983],
                                    None,
                                    Response {
                                        thickness: 0.4000000059604645_f32,
                                        friction: 1.0_f32,
                                        bounce: 1.5_f32,
                                        correction: 1.0_f32,
                                    },
                                    0,
                                );
                                t1984 = (t1944 * 0.44999998807907104_f32);
                                t1985 = (t1942 * 0.44999998807907104_f32);
                                t1986 = (t1940 * 0.44999998807907104_f32);
                                t1987 = (axis[0] * 20.0_f32);
                                t1988 = (axis[1] * 20.0_f32);
                                t1989 = (axis[2] * 20.0_f32);
                                t1990 = (t1933 * 6.0_f32);
                                t1991 = (t1934 * 6.0_f32);
                                t1992 = (t1935 * 6.0_f32);
                                t1993 = (t1990 + origin[0]);
                                t1994 = (t1991 + origin[1]);
                                t1995 = (t1992 + origin[2]);
                                t1996 = (t1993 - t1987);
                                t1997 = (t1994 - t1988);
                                t1998 = (t1995 - t1989);
                                t1999 = (t1996 - t1984);
                                t2000 = (t1997 - t1985);
                                t2001 = (t1998 - t1986);
                                geometry_contact(
                                    v,
                                    w,
                                    "point",
                                    [t1999, t2000, t2001],
                                    None,
                                    Response {
                                        thickness: 0.4000000059604645_f32,
                                        friction: 1.0_f32,
                                        bounce: 1.5_f32,
                                        correction: 1.0_f32,
                                    },
                                    0,
                                );
                            } else {
                                t2002 = (axis[0] * 0.2982749938964844_f32);
                                t2003 = (axis[1] * 0.2982749938964844_f32);
                                t2004 = (axis[2] * 0.2982749938964844_f32);
                                t2005 = (t1944 * 0.954479992389679_f32);
                                t2006 = (t1942 * 0.954479992389679_f32);
                                t2007 = (t1940 * 0.954479992389679_f32);
                                t2008 = (t2005 - t2002);
                                t2009 = (t2006 - t2003);
                                t2010 = (t2007 - t2004);
                                t2011 = !(t1950 > -6.0_f32);
                                if t2011 {
                                } else {
                                    t2012 = !(6.0_f32 > t1950);
                                    if t2012 {
                                    } else {
                                        t2013 = (t2008 * 0.25_f32);
                                        t2014 = (t2009 * 0.25_f32);
                                        t2015 = (t2010 * 0.25_f32);
                                        t2016 = (axis[0] * 16.0_f32);
                                        t2017 = (axis[1] * 16.0_f32);
                                        t2018 = (axis[2] * 16.0_f32);
                                        t2019 = (origin[0] - t2016);
                                        t2020 = (origin[1] - t2017);
                                        t2021 = (origin[2] - t2018);
                                        t2022 = (t2019 - t2013);
                                        t2023 = (t2020 - t2014);
                                        t2024 = (t2021 - t2015);
                                        t2025 = v.param(104);
                                        geometry_contact(
                                            v,
                                            w,
                                            "plane",
                                            [t2022, t2023, t2024],
                                            Some([t2008, t2009, t2010]),
                                            Response {
                                                thickness: 0.25_f32,
                                                friction: t2025,
                                                bounce: 0.30000001192092896_f32,
                                                correction: 0.029999999329447746_f32,
                                            },
                                            2,
                                        );
                                    }
                                }
                                t2032 = (t1959 + 16.0_f32);
                                t2033 = (t2032 * 0.3125_f32);
                                t2034 = (t1955 - t2033);
                                t2035 = !(0.800000011920929_f32 > t2034);
                                if t2035 {
                                } else {
                                    t2036 = (t1933 * 6.0_f32);
                                    t2037 = (t1934 * 6.0_f32);
                                    t2038 = (t1935 * 6.0_f32);
                                    t2039 = (t2036 + origin[0]);
                                    t2040 = (t2037 + origin[1]);
                                    t2041 = (t2038 + origin[2]);
                                    geometry_contact(
                                        v,
                                        w,
                                        "plane",
                                        [t2039, t2040, t2041],
                                        Some([t1933, t1934, t1935]),
                                        Response {
                                            thickness: 0.4000000059604645_f32,
                                            friction: 1.0_f32,
                                            bounce: 1.5_f32,
                                            correction: 1.0_f32,
                                        },
                                        0,
                                    );
                                    t2042 = (t1933 * 6.0_f32);
                                    t2043 = (t1934 * 6.0_f32);
                                    t2044 = (t1935 * 6.0_f32);
                                    t2045 = (origin[0] - t2042);
                                    t2046 = (origin[1] - t2043);
                                    t2047 = (origin[2] - t2044);
                                    geometry_contact(
                                        v,
                                        w,
                                        "plane",
                                        [t2045, t2046, t2047],
                                        Some([t1933, t1934, t1935]),
                                        Response {
                                            thickness: 0.4000000059604645_f32,
                                            friction: 1.0_f32,
                                            bounce: 1.5_f32,
                                            correction: 1.0_f32,
                                        },
                                        0,
                                    );
                                }
                                t2051 = (axis[0] * 8.0_f32);
                                t2052 = (axis[1] * 8.0_f32);
                                t2053 = (axis[2] * 8.0_f32);
                                t2054 = (t1944 * 3.0_f32);
                                t2055 = (t1942 * 3.0_f32);
                                t2056 = (t1940 * 3.0_f32);
                                t2057 = (t2051 + t2054);
                                t2058 = (t2052 + t2055);
                                t2059 = (t2053 + t2056);
                                t2060 = (t1944 * 0.800000011920929_f32);
                                t2061 = (t1942 * 0.800000011920929_f32);
                                t2062 = (t1940 * 0.800000011920929_f32);
                                t2063 = (axis[0] * 16.0_f32);
                                t2064 = (axis[1] * 16.0_f32);
                                t2065 = (axis[2] * 16.0_f32);
                                t2066 = (t1933 * 6.0_f32);
                                t2067 = (t1934 * 6.0_f32);
                                t2068 = (t1935 * 6.0_f32);
                                t2069 = (origin[0] - t2066);
                                t2070 = (origin[1] - t2067);
                                t2071 = (origin[2] - t2068);
                                t2072 = (t2069 - t2063);
                                t2073 = (t2070 - t2064);
                                t2074 = (t2071 - t2065);
                                t2075 = (t2060 + t2072);
                                t2076 = (t2061 + t2073);
                                t2077 = (t2062 + t2074);
                                geometry_contact(
                                    v,
                                    w,
                                    "line",
                                    [t2075, t2076, t2077],
                                    Some([t2057, t2058, t2059]),
                                    Response {
                                        thickness: 0.4000000059604645_f32,
                                        friction: 1.0_f32,
                                        bounce: 1.5_f32,
                                        correction: 1.0_f32,
                                    },
                                    0,
                                );
                                t2078 = (axis[0] * 8.0_f32);
                                t2079 = (axis[1] * 8.0_f32);
                                t2080 = (axis[2] * 8.0_f32);
                                t2081 = (t1944 * 3.0_f32);
                                t2082 = (t1942 * 3.0_f32);
                                t2083 = (t1940 * 3.0_f32);
                                t2084 = (t2078 + t2081);
                                t2085 = (t2079 + t2082);
                                t2086 = (t2080 + t2083);
                                t2087 = (t1944 * 0.800000011920929_f32);
                                t2088 = (t1942 * 0.800000011920929_f32);
                                t2089 = (t1940 * 0.800000011920929_f32);
                                t2090 = (axis[0] * 16.0_f32);
                                t2091 = (axis[1] * 16.0_f32);
                                t2092 = (axis[2] * 16.0_f32);
                                t2093 = (t1933 * 6.0_f32);
                                t2094 = (t1934 * 6.0_f32);
                                t2095 = (t1935 * 6.0_f32);
                                t2096 = (t2093 + origin[0]);
                                t2097 = (t2094 + origin[1]);
                                t2098 = (t2095 + origin[2]);
                                t2099 = (t2096 - t2090);
                                t2100 = (t2097 - t2091);
                                t2101 = (t2098 - t2092);
                                t2102 = (t2087 + t2099);
                                t2103 = (t2088 + t2100);
                                t2104 = (t2089 + t2101);
                                geometry_contact(
                                    v,
                                    w,
                                    "line",
                                    [t2102, t2103, t2104],
                                    Some([t2084, t2085, t2086]),
                                    Response {
                                        thickness: 0.4000000059604645_f32,
                                        friction: 1.0_f32,
                                        bounce: 1.5_f32,
                                        correction: 1.0_f32,
                                    },
                                    0,
                                );
                            }
                        } else {
                            t2111 = (t1959 + 9.0_f32);
                            t2112 = (-7.0_f32 - t1959);
                            t2113 = (t1944 * t2111);
                            t2114 = (t1942 * t2111);
                            t2115 = (t1940 * t2111);
                            t2116 = (axis[0] * 0.2982749938964844_f32);
                            t2117 = (axis[1] * 0.2982749938964844_f32);
                            t2118 = (axis[2] * 0.2982749938964844_f32);
                            t2119 = (t1944 * 0.954479992389679_f32);
                            t2120 = (t1942 * 0.954479992389679_f32);
                            t2121 = (t1940 * 0.954479992389679_f32);
                            t2122 = (t2119 - t2116);
                            t2123 = (t2120 - t2117);
                            t2124 = (t2121 - t2118);
                            t2125 = (t2122 * t2112);
                            t2126 = (t2123 * t2112);
                            t2127 = (t2124 * t2112);
                            t2128 = (t2113 + t2125);
                            t2129 = (t2114 + t2126);
                            t2130 = (t2115 + t2127);
                            t2131 = (t2128 * 0.5_f32);
                            t2132 = (t2129 * 0.5_f32);
                            t2133 = (t2130 * 0.5_f32);
                            t2134 = !(t1950 > -6.0_f32);
                            if t2134 {
                            } else {
                                t2135 = !(6.0_f32 > t1950);
                                if t2135 {
                                } else {
                                    t2136 = (t1959 + 7.0_f32);
                                    t2137 = (t2131 * 0.25_f32);
                                    t2138 = (t2132 * 0.25_f32);
                                    t2139 = (t2133 * 0.25_f32);
                                    t2140 = (t2136 * t2136);
                                    t2141 = (t2140 * 0.078125_f32);
                                    t2142 = (2.5_f32 - t2141);
                                    t2143 = (t1944 * t2142);
                                    t2144 = (t1942 * t2142);
                                    t2145 = (t1940 * t2142);
                                    t2146 = (axis[0] * t1959);
                                    t2147 = (axis[1] * t1959);
                                    t2148 = (axis[2] * t1959);
                                    t2149 = (t2146 + origin[0]);
                                    t2150 = (t2147 + origin[1]);
                                    t2151 = (t2148 + origin[2]);
                                    t2152 = (t2143 + t2149);
                                    t2153 = (t2144 + t2150);
                                    t2154 = (t2145 + t2151);
                                    t2155 = (t2152 - t2137);
                                    t2156 = (t2153 - t2138);
                                    t2157 = (t2154 - t2139);
                                    t2158 = v.param(104);
                                    geometry_contact(
                                        v,
                                        w,
                                        "plane",
                                        [t2155, t2156, t2157],
                                        Some([t2131, t2132, t2133]),
                                        Response {
                                            thickness: 0.25_f32,
                                            friction: t2158,
                                            bounce: 0.30000001192092896_f32,
                                            correction: 0.029999999329447746_f32,
                                        },
                                        2,
                                    );
                                }
                            }
                            t2171 = (axis[0] * t2111);
                            t2172 = (axis[1] * t2111);
                            t2173 = (axis[2] * t2111);
                            t2174 = (t1944 * 0.2982749938964844_f32);
                            t2175 = (t1942 * 0.2982749938964844_f32);
                            t2176 = (t1940 * 0.2982749938964844_f32);
                            t2177 = (axis[0] * 0.954479992389679_f32);
                            t2178 = (axis[1] * 0.954479992389679_f32);
                            t2179 = (axis[2] * 0.954479992389679_f32);
                            t2180 = (t2174 + t2177);
                            t2181 = (t2175 + t2178);
                            t2182 = (t2176 + t2179);
                            t2183 = (t2180 * t2112);
                            t2184 = (t2181 * t2112);
                            t2185 = (t2182 * t2112);
                            t2186 = (t2171 + t2183);
                            t2187 = (t2172 + t2184);
                            t2188 = (t2173 + t2185);
                            t2189 = (t2186 * 0.5_f32);
                            t2190 = (t2187 * 0.5_f32);
                            t2191 = (t2188 * 0.5_f32);
                            t2192 = (t1959 + 7.0_f32);
                            t2193 = (t2192 * t2192);
                            t2194 = (t2193 * 0.078125_f32);
                            t2195 = !(-8.0_f32 > t1959);
                            if t2195 {
                                t2196 = (3.299999952316284_f32 - t2194);
                                t2197 = !(t2196 > t1955);
                                if t2197 {
                                    t2198 = !(2.0_f32 > t1955);
                                    if t2198 {
                                    } else {
                                        t2199 = !(t1950 > -6.0_f32);
                                        if t2199 {
                                        } else {
                                            t2200 = !(6.0_f32 > t1950);
                                            if t2200 {
                                            } else {
                                                t2201 = (axis[0] * 8.0_f32);
                                                t2202 = (axis[1] * 8.0_f32);
                                                t2203 = (axis[2] * 8.0_f32);
                                                t2204 = (origin[0] - t2201);
                                                t2205 = (origin[1] - t2202);
                                                t2206 = (origin[2] - t2203);
                                                geometry_contact(
                                                    v,
                                                    w,
                                                    "plane",
                                                    [t2204, t2205, t2206],
                                                    Some([axis[0], axis[1], axis[2]]),
                                                    Response {
                                                        thickness: 0.4000000059604645_f32,
                                                        friction: 1.0_f32,
                                                        bounce: 1.5_f32,
                                                        correction: 1.0_f32,
                                                    },
                                                    0,
                                                );
                                            }
                                        }
                                        t2219 = (axis[0] * 8.0_f32);
                                        t2220 = (axis[1] * 8.0_f32);
                                        t2221 = (axis[2] * 8.0_f32);
                                        t2222 = (t1933 * 6.0_f32);
                                        t2223 = (t1934 * 6.0_f32);
                                        t2224 = (t1935 * 6.0_f32);
                                        t2225 = (origin[0] - t2222);
                                        t2226 = (origin[1] - t2223);
                                        t2227 = (origin[2] - t2224);
                                        t2228 = (t2225 - t2219);
                                        t2229 = (t2226 - t2220);
                                        t2230 = (t2227 - t2221);
                                        geometry_contact(
                                            v,
                                            w,
                                            "line",
                                            [t2228, t2229, t2230],
                                            Some([t1944, t1942, t1940]),
                                            Response {
                                                thickness: 0.4000000059604645_f32,
                                                friction: 1.0_f32,
                                                bounce: 1.5_f32,
                                                correction: 1.0_f32,
                                            },
                                            0,
                                        );
                                        t2231 = (axis[0] * 8.0_f32);
                                        t2232 = (axis[1] * 8.0_f32);
                                        t2233 = (axis[2] * 8.0_f32);
                                        t2234 = (t1933 * 6.0_f32);
                                        t2235 = (t1934 * 6.0_f32);
                                        t2236 = (t1935 * 6.0_f32);
                                        t2237 = (t2234 + origin[0]);
                                        t2238 = (t2235 + origin[1]);
                                        t2239 = (t2236 + origin[2]);
                                        t2240 = (t2237 - t2231);
                                        t2241 = (t2238 - t2232);
                                        t2242 = (t2239 - t2233);
                                        geometry_contact(
                                            v,
                                            w,
                                            "line",
                                            [t2240, t2241, t2242],
                                            Some([t1944, t1942, t1940]),
                                            Response {
                                                thickness: 0.4000000059604645_f32,
                                                friction: 1.0_f32,
                                                bounce: 1.5_f32,
                                                correction: 1.0_f32,
                                            },
                                            0,
                                        );
                                    }
                                } else {
                                    t2249 = (2.4000000953674316_f32 - t2194);
                                    t2250 = !(t1955 > t2249);
                                    if t2250 {
                                        t2251 = !(2.0_f32 > t1955);
                                        if t2251 {
                                        } else {
                                            t2252 = !(t1950 > -6.0_f32);
                                            if t2252 {
                                            } else {
                                                t2253 = !(6.0_f32 > t1950);
                                                if t2253 {
                                                } else {
                                                    t2254 = (axis[0] * 8.0_f32);
                                                    t2255 = (axis[1] * 8.0_f32);
                                                    t2256 = (axis[2] * 8.0_f32);
                                                    t2257 = (origin[0] - t2254);
                                                    t2258 = (origin[1] - t2255);
                                                    t2259 = (origin[2] - t2256);
                                                    geometry_contact(
                                                        v,
                                                        w,
                                                        "plane",
                                                        [t2257, t2258, t2259],
                                                        Some([axis[0], axis[1], axis[2]]),
                                                        Response {
                                                            thickness: 0.4000000059604645_f32,
                                                            friction: 1.0_f32,
                                                            bounce: 1.5_f32,
                                                            correction: 1.0_f32,
                                                        },
                                                        0,
                                                    );
                                                }
                                            }
                                            t2272 = (axis[0] * 8.0_f32);
                                            t2273 = (axis[1] * 8.0_f32);
                                            t2274 = (axis[2] * 8.0_f32);
                                            t2275 = (t1933 * 6.0_f32);
                                            t2276 = (t1934 * 6.0_f32);
                                            t2277 = (t1935 * 6.0_f32);
                                            t2278 = (origin[0] - t2275);
                                            t2279 = (origin[1] - t2276);
                                            t2280 = (origin[2] - t2277);
                                            t2281 = (t2278 - t2272);
                                            t2282 = (t2279 - t2273);
                                            t2283 = (t2280 - t2274);
                                            geometry_contact(
                                                v,
                                                w,
                                                "line",
                                                [t2281, t2282, t2283],
                                                Some([t1944, t1942, t1940]),
                                                Response {
                                                    thickness: 0.4000000059604645_f32,
                                                    friction: 1.0_f32,
                                                    bounce: 1.5_f32,
                                                    correction: 1.0_f32,
                                                },
                                                0,
                                            );
                                            t2284 = (axis[0] * 8.0_f32);
                                            t2285 = (axis[1] * 8.0_f32);
                                            t2286 = (axis[2] * 8.0_f32);
                                            t2287 = (t1933 * 6.0_f32);
                                            t2288 = (t1934 * 6.0_f32);
                                            t2289 = (t1935 * 6.0_f32);
                                            t2290 = (t2287 + origin[0]);
                                            t2291 = (t2288 + origin[1]);
                                            t2292 = (t2289 + origin[2]);
                                            t2293 = (t2290 - t2284);
                                            t2294 = (t2291 - t2285);
                                            t2295 = (t2292 - t2286);
                                            geometry_contact(
                                                v,
                                                w,
                                                "line",
                                                [t2293, t2294, t2295],
                                                Some([t1944, t1942, t1940]),
                                                Response {
                                                    thickness: 0.4000000059604645_f32,
                                                    friction: 1.0_f32,
                                                    bounce: 1.5_f32,
                                                    correction: 1.0_f32,
                                                },
                                                0,
                                            );
                                        }
                                    } else {
                                        t2302 = (t1933 * 6.0_f32);
                                        t2303 = (t1934 * 6.0_f32);
                                        t2304 = (t1935 * 6.0_f32);
                                        t2305 = (t2302 + origin[0]);
                                        t2306 = (t2303 + origin[1]);
                                        t2307 = (t2304 + origin[2]);
                                        geometry_contact(
                                            v,
                                            w,
                                            "plane",
                                            [t2305, t2306, t2307],
                                            Some([t1933, t1934, t1935]),
                                            Response {
                                                thickness: 0.4000000059604645_f32,
                                                friction: 1.0_f32,
                                                bounce: 1.5_f32,
                                                correction: 1.0_f32,
                                            },
                                            0,
                                        );
                                        t2308 = (t1933 * 6.0_f32);
                                        t2309 = (t1934 * 6.0_f32);
                                        t2310 = (t1935 * 6.0_f32);
                                        t2311 = (origin[0] - t2308);
                                        t2312 = (origin[1] - t2309);
                                        t2313 = (origin[2] - t2310);
                                        geometry_contact(
                                            v,
                                            w,
                                            "plane",
                                            [t2311, t2312, t2313],
                                            Some([t1933, t1934, t1935]),
                                            Response {
                                                thickness: 0.4000000059604645_f32,
                                                friction: 1.0_f32,
                                                bounce: 1.5_f32,
                                                correction: 1.0_f32,
                                            },
                                            0,
                                        );
                                    }
                                }
                                t2326 = (2.4000000953674316_f32 - t2194);
                                t2327 = (t1944 * t2326);
                                t2328 = (t1942 * t2326);
                                t2329 = (t1940 * t2326);
                                t2330 = (axis[0] * t1959);
                                t2331 = (axis[1] * t1959);
                                t2332 = (axis[2] * t1959);
                                t2333 = (t1933 * 6.0_f32);
                                t2334 = (t1934 * 6.0_f32);
                                t2335 = (t1935 * 6.0_f32);
                                t2336 = (origin[0] - t2333);
                                t2337 = (origin[1] - t2334);
                                t2338 = (origin[2] - t2335);
                                t2339 = (t2330 + t2336);
                                t2340 = (t2331 + t2337);
                                t2341 = (t2332 + t2338);
                                t2342 = (t2327 + t2339);
                                t2343 = (t2328 + t2340);
                                t2344 = (t2329 + t2341);
                                geometry_contact(
                                    v,
                                    w,
                                    "line",
                                    [t2342, t2343, t2344],
                                    Some([t2189, t2190, t2191]),
                                    Response {
                                        thickness: 0.4000000059604645_f32,
                                        friction: 1.0_f32,
                                        bounce: 1.5_f32,
                                        correction: 1.0_f32,
                                    },
                                    0,
                                );
                                t2345 = (t1944 * t2326);
                                t2346 = (t1942 * t2326);
                                t2347 = (t1940 * t2326);
                                t2348 = (axis[0] * t1959);
                                t2349 = (axis[1] * t1959);
                                t2350 = (axis[2] * t1959);
                                t2351 = (t1933 * 6.0_f32);
                                t2352 = (t1934 * 6.0_f32);
                                t2353 = (t1935 * 6.0_f32);
                                t2354 = (t2351 + origin[0]);
                                t2355 = (t2352 + origin[1]);
                                t2356 = (t2353 + origin[2]);
                                t2357 = (t2348 + t2354);
                                t2358 = (t2349 + t2355);
                                t2359 = (t2350 + t2356);
                                t2360 = (t2345 + t2357);
                                t2361 = (t2346 + t2358);
                                t2362 = (t2347 + t2359);
                                geometry_contact(
                                    v,
                                    w,
                                    "line",
                                    [t2360, t2361, t2362],
                                    Some([t2189, t2190, t2191]),
                                    Response {
                                        thickness: 0.4000000059604645_f32,
                                        friction: 1.0_f32,
                                        bounce: 1.5_f32,
                                        correction: 1.0_f32,
                                    },
                                    0,
                                );
                            } else {
                                t2363 = (3.299999952316284_f32 - t2194);
                                t2364 = !(t2363 > t1955);
                                if t2364 {
                                } else {
                                    t2365 = (t1933 * 6.0_f32);
                                    t2366 = (t1934 * 6.0_f32);
                                    t2367 = (t1935 * 6.0_f32);
                                    t2368 = (t2365 + origin[0]);
                                    t2369 = (t2366 + origin[1]);
                                    t2370 = (t2367 + origin[2]);
                                    geometry_contact(
                                        v,
                                        w,
                                        "plane",
                                        [t2368, t2369, t2370],
                                        Some([t1933, t1934, t1935]),
                                        Response {
                                            thickness: 0.4000000059604645_f32,
                                            friction: 1.0_f32,
                                            bounce: 1.5_f32,
                                            correction: 1.0_f32,
                                        },
                                        0,
                                    );
                                    t2371 = (t1933 * 6.0_f32);
                                    t2372 = (t1934 * 6.0_f32);
                                    t2373 = (t1935 * 6.0_f32);
                                    t2374 = (origin[0] - t2371);
                                    t2375 = (origin[1] - t2372);
                                    t2376 = (origin[2] - t2373);
                                    geometry_contact(
                                        v,
                                        w,
                                        "plane",
                                        [t2374, t2375, t2376],
                                        Some([t1933, t1934, t1935]),
                                        Response {
                                            thickness: 0.4000000059604645_f32,
                                            friction: 1.0_f32,
                                            bounce: 1.5_f32,
                                            correction: 1.0_f32,
                                        },
                                        0,
                                    );
                                }
                            }
                            t2391 = if t2195 { t2196 } else { t2363 };
                            t2392 = (t1944 * t2391);
                            t2393 = (t1942 * t2391);
                            t2394 = (t1940 * t2391);
                            t2395 = (axis[0] * t1959);
                            t2396 = (axis[1] * t1959);
                            t2397 = (axis[2] * t1959);
                            t2398 = (t1933 * 6.0_f32);
                            t2399 = (t1934 * 6.0_f32);
                            t2400 = (t1935 * 6.0_f32);
                            t2401 = (origin[0] - t2398);
                            t2402 = (origin[1] - t2399);
                            t2403 = (origin[2] - t2400);
                            t2404 = (t2395 + t2401);
                            t2405 = (t2396 + t2402);
                            t2406 = (t2397 + t2403);
                            t2407 = (t2392 + t2404);
                            t2408 = (t2393 + t2405);
                            t2409 = (t2394 + t2406);
                            geometry_contact(
                                v,
                                w,
                                "line",
                                [t2407, t2408, t2409],
                                Some([t2189, t2190, t2191]),
                                Response {
                                    thickness: 0.4000000059604645_f32,
                                    friction: 1.0_f32,
                                    bounce: 1.5_f32,
                                    correction: 1.0_f32,
                                },
                                0,
                            );
                            t2410 = (t1944 * t2391);
                            t2411 = (t1942 * t2391);
                            t2412 = (t1940 * t2391);
                            t2413 = (axis[0] * t1959);
                            t2414 = (axis[1] * t1959);
                            t2415 = (axis[2] * t1959);
                            t2416 = (t1933 * 6.0_f32);
                            t2417 = (t1934 * 6.0_f32);
                            t2418 = (t1935 * 6.0_f32);
                            t2419 = (t2416 + origin[0]);
                            t2420 = (t2417 + origin[1]);
                            t2421 = (t2418 + origin[2]);
                            t2422 = (t2413 + t2419);
                            t2423 = (t2414 + t2420);
                            t2424 = (t2415 + t2421);
                            t2425 = (t2410 + t2422);
                            t2426 = (t2411 + t2423);
                            t2427 = (t2412 + t2424);
                            geometry_contact(
                                v,
                                w,
                                "line",
                                [t2425, t2426, t2427],
                                Some([t2189, t2190, t2191]),
                                Response {
                                    thickness: 0.4000000059604645_f32,
                                    friction: 1.0_f32,
                                    bounce: 1.5_f32,
                                    correction: 1.0_f32,
                                },
                                0,
                            );
                        }
                    } else {
                        t2436 = !(t1950 > -6.0_f32);
                        if t2436 {
                        } else {
                            t2437 = !(6.0_f32 > t1950);
                            if t2437 {
                            } else {
                                t2438 = (t1944 * 2.25_f32);
                                t2439 = (t1942 * 2.25_f32);
                                t2440 = (t1940 * 2.25_f32);
                                t2441 = (t2438 + origin[0]);
                                t2442 = (t2439 + origin[1]);
                                t2443 = (t2440 + origin[2]);
                                t2444 = v.param(104);
                                geometry_contact(
                                    v,
                                    w,
                                    "plane",
                                    [t2441, t2442, t2443],
                                    Some([t1944, t1942, t1940]),
                                    Response {
                                        thickness: 0.25_f32,
                                        friction: t2444,
                                        bounce: 0.30000001192092896_f32,
                                        correction: 0.029999999329447746_f32,
                                    },
                                    2,
                                );
                            }
                        }
                        t2445 = !(3.299999952316284_f32 > t1955);
                        if t2445 {
                            t2446 = !(2.0_f32 > t1955);
                            if t2446 {
                            } else {
                                t2447 = !(t1950 > -6.0_f32);
                                if t2447 {
                                } else {
                                    t2448 = !(6.0_f32 > t1950);
                                    if t2448 {
                                    } else {
                                        t2449 = (axis[0] * 8.0_f32);
                                        t2450 = (axis[1] * 8.0_f32);
                                        t2451 = (axis[2] * 8.0_f32);
                                        t2452 = (t2449 + origin[0]);
                                        t2453 = (t2450 + origin[1]);
                                        t2454 = (t2451 + origin[2]);
                                        geometry_contact(
                                            v,
                                            w,
                                            "plane",
                                            [t2452, t2453, t2454],
                                            Some([axis[0], axis[1], axis[2]]),
                                            Response {
                                                thickness: 0.4000000059604645_f32,
                                                friction: 1.0_f32,
                                                bounce: 1.5_f32,
                                                correction: 1.0_f32,
                                            },
                                            0,
                                        );
                                        t2455 = (axis[0] * 8.0_f32);
                                        t2456 = (axis[1] * 8.0_f32);
                                        t2457 = (axis[2] * 8.0_f32);
                                        t2458 = (origin[0] - t2455);
                                        t2459 = (origin[1] - t2456);
                                        t2460 = (origin[2] - t2457);
                                        geometry_contact(
                                            v,
                                            w,
                                            "plane",
                                            [t2458, t2459, t2460],
                                            Some([axis[0], axis[1], axis[2]]),
                                            Response {
                                                thickness: 0.4000000059604645_f32,
                                                friction: 1.0_f32,
                                                bounce: 1.5_f32,
                                                correction: 1.0_f32,
                                            },
                                            0,
                                        );
                                    }
                                }
                                t2461 = (axis[0] * 8.0_f32);
                                t2462 = (axis[1] * 8.0_f32);
                                t2463 = (axis[2] * 8.0_f32);
                                t2464 = (t1933 * 6.0_f32);
                                t2465 = (t1934 * 6.0_f32);
                                t2466 = (t1935 * 6.0_f32);
                                t2467 = (origin[0] - t2464);
                                t2468 = (origin[1] - t2465);
                                t2469 = (origin[2] - t2466);
                                t2470 = (t2461 + t2467);
                                t2471 = (t2462 + t2468);
                                t2472 = (t2463 + t2469);
                                geometry_contact(
                                    v,
                                    w,
                                    "line",
                                    [t2470, t2471, t2472],
                                    Some([t1944, t1942, t1940]),
                                    Response {
                                        thickness: 0.4000000059604645_f32,
                                        friction: 1.0_f32,
                                        bounce: 1.5_f32,
                                        correction: 1.0_f32,
                                    },
                                    0,
                                );
                                t2473 = (axis[0] * 8.0_f32);
                                t2474 = (axis[1] * 8.0_f32);
                                t2475 = (axis[2] * 8.0_f32);
                                t2476 = (t1933 * 6.0_f32);
                                t2477 = (t1934 * 6.0_f32);
                                t2478 = (t1935 * 6.0_f32);
                                t2479 = (t2476 + origin[0]);
                                t2480 = (t2477 + origin[1]);
                                t2481 = (t2478 + origin[2]);
                                t2482 = (t2473 + t2479);
                                t2483 = (t2474 + t2480);
                                t2484 = (t2475 + t2481);
                                geometry_contact(
                                    v,
                                    w,
                                    "line",
                                    [t2482, t2483, t2484],
                                    Some([t1944, t1942, t1940]),
                                    Response {
                                        thickness: 0.4000000059604645_f32,
                                        friction: 1.0_f32,
                                        bounce: 1.5_f32,
                                        correction: 1.0_f32,
                                    },
                                    0,
                                );
                                t2485 = (axis[0] * 8.0_f32);
                                t2486 = (axis[1] * 8.0_f32);
                                t2487 = (axis[2] * 8.0_f32);
                                t2488 = (t1933 * 6.0_f32);
                                t2489 = (t1934 * 6.0_f32);
                                t2490 = (t1935 * 6.0_f32);
                                t2491 = (origin[0] - t2488);
                                t2492 = (origin[1] - t2489);
                                t2493 = (origin[2] - t2490);
                                t2494 = (t2491 - t2485);
                                t2495 = (t2492 - t2486);
                                t2496 = (t2493 - t2487);
                                geometry_contact(
                                    v,
                                    w,
                                    "line",
                                    [t2494, t2495, t2496],
                                    Some([t1944, t1942, t1940]),
                                    Response {
                                        thickness: 0.4000000059604645_f32,
                                        friction: 1.0_f32,
                                        bounce: 1.5_f32,
                                        correction: 1.0_f32,
                                    },
                                    0,
                                );
                                t2497 = (axis[0] * 8.0_f32);
                                t2498 = (axis[1] * 8.0_f32);
                                t2499 = (axis[2] * 8.0_f32);
                                t2500 = (t1933 * 6.0_f32);
                                t2501 = (t1934 * 6.0_f32);
                                t2502 = (t1935 * 6.0_f32);
                                t2503 = (t2500 + origin[0]);
                                t2504 = (t2501 + origin[1]);
                                t2505 = (t2502 + origin[2]);
                                t2506 = (t2503 - t2497);
                                t2507 = (t2504 - t2498);
                                t2508 = (t2505 - t2499);
                                geometry_contact(
                                    v,
                                    w,
                                    "line",
                                    [t2506, t2507, t2508],
                                    Some([t1944, t1942, t1940]),
                                    Response {
                                        thickness: 0.4000000059604645_f32,
                                        friction: 1.0_f32,
                                        bounce: 1.5_f32,
                                        correction: 1.0_f32,
                                    },
                                    0,
                                );
                            }
                        } else {
                            t2509 = !(t1955 > 2.4000000953674316_f32);
                            if t2509 {
                                t2510 = !(2.0_f32 > t1955);
                                if t2510 {
                                } else {
                                    t2511 = !(t1950 > -6.0_f32);
                                    if t2511 {
                                    } else {
                                        t2512 = !(6.0_f32 > t1950);
                                        if t2512 {
                                        } else {
                                            t2513 = (axis[0] * 8.0_f32);
                                            t2514 = (axis[1] * 8.0_f32);
                                            t2515 = (axis[2] * 8.0_f32);
                                            t2516 = (t2513 + origin[0]);
                                            t2517 = (t2514 + origin[1]);
                                            t2518 = (t2515 + origin[2]);
                                            geometry_contact(
                                                v,
                                                w,
                                                "plane",
                                                [t2516, t2517, t2518],
                                                Some([axis[0], axis[1], axis[2]]),
                                                Response {
                                                    thickness: 0.4000000059604645_f32,
                                                    friction: 1.0_f32,
                                                    bounce: 1.5_f32,
                                                    correction: 1.0_f32,
                                                },
                                                0,
                                            );
                                            t2519 = (axis[0] * 8.0_f32);
                                            t2520 = (axis[1] * 8.0_f32);
                                            t2521 = (axis[2] * 8.0_f32);
                                            t2522 = (origin[0] - t2519);
                                            t2523 = (origin[1] - t2520);
                                            t2524 = (origin[2] - t2521);
                                            geometry_contact(
                                                v,
                                                w,
                                                "plane",
                                                [t2522, t2523, t2524],
                                                Some([axis[0], axis[1], axis[2]]),
                                                Response {
                                                    thickness: 0.4000000059604645_f32,
                                                    friction: 1.0_f32,
                                                    bounce: 1.5_f32,
                                                    correction: 1.0_f32,
                                                },
                                                0,
                                            );
                                        }
                                    }
                                    t2525 = (axis[0] * 8.0_f32);
                                    t2526 = (axis[1] * 8.0_f32);
                                    t2527 = (axis[2] * 8.0_f32);
                                    t2528 = (t1933 * 6.0_f32);
                                    t2529 = (t1934 * 6.0_f32);
                                    t2530 = (t1935 * 6.0_f32);
                                    t2531 = (origin[0] - t2528);
                                    t2532 = (origin[1] - t2529);
                                    t2533 = (origin[2] - t2530);
                                    t2534 = (t2525 + t2531);
                                    t2535 = (t2526 + t2532);
                                    t2536 = (t2527 + t2533);
                                    geometry_contact(
                                        v,
                                        w,
                                        "line",
                                        [t2534, t2535, t2536],
                                        Some([t1944, t1942, t1940]),
                                        Response {
                                            thickness: 0.4000000059604645_f32,
                                            friction: 1.0_f32,
                                            bounce: 1.5_f32,
                                            correction: 1.0_f32,
                                        },
                                        0,
                                    );
                                    t2537 = (axis[0] * 8.0_f32);
                                    t2538 = (axis[1] * 8.0_f32);
                                    t2539 = (axis[2] * 8.0_f32);
                                    t2540 = (t1933 * 6.0_f32);
                                    t2541 = (t1934 * 6.0_f32);
                                    t2542 = (t1935 * 6.0_f32);
                                    t2543 = (t2540 + origin[0]);
                                    t2544 = (t2541 + origin[1]);
                                    t2545 = (t2542 + origin[2]);
                                    t2546 = (t2537 + t2543);
                                    t2547 = (t2538 + t2544);
                                    t2548 = (t2539 + t2545);
                                    geometry_contact(
                                        v,
                                        w,
                                        "line",
                                        [t2546, t2547, t2548],
                                        Some([t1944, t1942, t1940]),
                                        Response {
                                            thickness: 0.4000000059604645_f32,
                                            friction: 1.0_f32,
                                            bounce: 1.5_f32,
                                            correction: 1.0_f32,
                                        },
                                        0,
                                    );
                                    t2549 = (axis[0] * 8.0_f32);
                                    t2550 = (axis[1] * 8.0_f32);
                                    t2551 = (axis[2] * 8.0_f32);
                                    t2552 = (t1933 * 6.0_f32);
                                    t2553 = (t1934 * 6.0_f32);
                                    t2554 = (t1935 * 6.0_f32);
                                    t2555 = (origin[0] - t2552);
                                    t2556 = (origin[1] - t2553);
                                    t2557 = (origin[2] - t2554);
                                    t2558 = (t2555 - t2549);
                                    t2559 = (t2556 - t2550);
                                    t2560 = (t2557 - t2551);
                                    geometry_contact(
                                        v,
                                        w,
                                        "line",
                                        [t2558, t2559, t2560],
                                        Some([t1944, t1942, t1940]),
                                        Response {
                                            thickness: 0.4000000059604645_f32,
                                            friction: 1.0_f32,
                                            bounce: 1.5_f32,
                                            correction: 1.0_f32,
                                        },
                                        0,
                                    );
                                    t2561 = (axis[0] * 8.0_f32);
                                    t2562 = (axis[1] * 8.0_f32);
                                    t2563 = (axis[2] * 8.0_f32);
                                    t2564 = (t1933 * 6.0_f32);
                                    t2565 = (t1934 * 6.0_f32);
                                    t2566 = (t1935 * 6.0_f32);
                                    t2567 = (t2564 + origin[0]);
                                    t2568 = (t2565 + origin[1]);
                                    t2569 = (t2566 + origin[2]);
                                    t2570 = (t2567 - t2561);
                                    t2571 = (t2568 - t2562);
                                    t2572 = (t2569 - t2563);
                                    geometry_contact(
                                        v,
                                        w,
                                        "line",
                                        [t2570, t2571, t2572],
                                        Some([t1944, t1942, t1940]),
                                        Response {
                                            thickness: 0.4000000059604645_f32,
                                            friction: 1.0_f32,
                                            bounce: 1.5_f32,
                                            correction: 1.0_f32,
                                        },
                                        0,
                                    );
                                }
                            } else {
                                t2573 = (t1933 * 6.0_f32);
                                t2574 = (t1934 * 6.0_f32);
                                t2575 = (t1935 * 6.0_f32);
                                t2576 = (t2573 + origin[0]);
                                t2577 = (t2574 + origin[1]);
                                t2578 = (t2575 + origin[2]);
                                geometry_contact(
                                    v,
                                    w,
                                    "plane",
                                    [t2576, t2577, t2578],
                                    Some([t1933, t1934, t1935]),
                                    Response {
                                        thickness: 0.4000000059604645_f32,
                                        friction: 1.0_f32,
                                        bounce: 1.5_f32,
                                        correction: 1.0_f32,
                                    },
                                    0,
                                );
                                t2579 = (t1933 * 6.0_f32);
                                t2580 = (t1934 * 6.0_f32);
                                t2581 = (t1935 * 6.0_f32);
                                t2582 = (origin[0] - t2579);
                                t2583 = (origin[1] - t2580);
                                t2584 = (origin[2] - t2581);
                                geometry_contact(
                                    v,
                                    w,
                                    "plane",
                                    [t2582, t2583, t2584],
                                    Some([t1933, t1934, t1935]),
                                    Response {
                                        thickness: 0.4000000059604645_f32,
                                        friction: 1.0_f32,
                                        bounce: 1.5_f32,
                                        correction: 1.0_f32,
                                    },
                                    0,
                                );
                            }
                        }
                        t2585 = (t1944 * 3.299999952316284_f32);
                        t2586 = (t1942 * 3.299999952316284_f32);
                        t2587 = (t1940 * 3.299999952316284_f32);
                        t2588 = (t1933 * 6.0_f32);
                        t2589 = (t1934 * 6.0_f32);
                        t2590 = (t1935 * 6.0_f32);
                        t2591 = (origin[0] - t2588);
                        t2592 = (origin[1] - t2589);
                        t2593 = (origin[2] - t2590);
                        t2594 = (t2585 + t2591);
                        t2595 = (t2586 + t2592);
                        t2596 = (t2587 + t2593);
                        geometry_contact(
                            v,
                            w,
                            "line",
                            [t2594, t2595, t2596],
                            Some([axis[0], axis[1], axis[2]]),
                            Response {
                                thickness: 0.4000000059604645_f32,
                                friction: 1.0_f32,
                                bounce: 1.5_f32,
                                correction: 1.0_f32,
                            },
                            0,
                        );
                        t2597 = (t1944 * 3.299999952316284_f32);
                        t2598 = (t1942 * 3.299999952316284_f32);
                        t2599 = (t1940 * 3.299999952316284_f32);
                        t2600 = (t1933 * 6.0_f32);
                        t2601 = (t1934 * 6.0_f32);
                        t2602 = (t1935 * 6.0_f32);
                        t2603 = (t2600 + origin[0]);
                        t2604 = (t2601 + origin[1]);
                        t2605 = (t2602 + origin[2]);
                        t2606 = (t2597 + t2603);
                        t2607 = (t2598 + t2604);
                        t2608 = (t2599 + t2605);
                        geometry_contact(
                            v,
                            w,
                            "line",
                            [t2606, t2607, t2608],
                            Some([axis[0], axis[1], axis[2]]),
                            Response {
                                thickness: 0.4000000059604645_f32,
                                friction: 1.0_f32,
                                bounce: 1.5_f32,
                                correction: 1.0_f32,
                            },
                            0,
                        );
                        t2609 = (t1944 * 2.4000000953674316_f32);
                        t2610 = (t1942 * 2.4000000953674316_f32);
                        t2611 = (t1940 * 2.4000000953674316_f32);
                        t2612 = (t1933 * 6.0_f32);
                        t2613 = (t1934 * 6.0_f32);
                        t2614 = (t1935 * 6.0_f32);
                        t2615 = (origin[0] - t2612);
                        t2616 = (origin[1] - t2613);
                        t2617 = (origin[2] - t2614);
                        t2618 = (t2609 + t2615);
                        t2619 = (t2610 + t2616);
                        t2620 = (t2611 + t2617);
                        geometry_contact(
                            v,
                            w,
                            "line",
                            [t2618, t2619, t2620],
                            Some([axis[0], axis[1], axis[2]]),
                            Response {
                                thickness: 0.4000000059604645_f32,
                                friction: 1.0_f32,
                                bounce: 1.5_f32,
                                correction: 1.0_f32,
                            },
                            0,
                        );
                        t2621 = (t1944 * 2.4000000953674316_f32);
                        t2622 = (t1942 * 2.4000000953674316_f32);
                        t2623 = (t1940 * 2.4000000953674316_f32);
                        t2624 = (t1933 * 6.0_f32);
                        t2625 = (t1934 * 6.0_f32);
                        t2626 = (t1935 * 6.0_f32);
                        t2627 = (t2624 + origin[0]);
                        t2628 = (t2625 + origin[1]);
                        t2629 = (t2626 + origin[2]);
                        t2630 = (t2621 + t2627);
                        t2631 = (t2622 + t2628);
                        t2632 = (t2623 + t2629);
                        geometry_contact(
                            v,
                            w,
                            "line",
                            [t2630, t2631, t2632],
                            Some([axis[0], axis[1], axis[2]]),
                            Response {
                                thickness: 0.4000000059604645_f32,
                                friction: 1.0_f32,
                                bounce: 1.5_f32,
                                correction: 1.0_f32,
                            },
                            0,
                        );
                    }
                } else {
                    t2641 = (9.0_f32 - t1959);
                    t2642 = (t1959 - 7.0_f32);
                    t2643 = (t1944 * t2641);
                    t2644 = (t1942 * t2641);
                    t2645 = (t1940 * t2641);
                    t2646 = (axis[0] * 0.2982749938964844_f32);
                    t2647 = (axis[1] * 0.2982749938964844_f32);
                    t2648 = (axis[2] * 0.2982749938964844_f32);
                    t2649 = (t1944 * 0.954479992389679_f32);
                    t2650 = (t1942 * 0.954479992389679_f32);
                    t2651 = (t1940 * 0.954479992389679_f32);
                    t2652 = (t2646 + t2649);
                    t2653 = (t2647 + t2650);
                    t2654 = (t2648 + t2651);
                    t2655 = (t2652 * t2642);
                    t2656 = (t2653 * t2642);
                    t2657 = (t2654 * t2642);
                    t2658 = (t2643 + t2655);
                    t2659 = (t2644 + t2656);
                    t2660 = (t2645 + t2657);
                    t2661 = (t2658 * 0.5_f32);
                    t2662 = (t2659 * 0.5_f32);
                    t2663 = (t2660 * 0.5_f32);
                    t2664 = !(t1950 > -6.0_f32);
                    if t2664 {
                    } else {
                        t2665 = !(6.0_f32 > t1950);
                        if t2665 {
                        } else {
                            t2666 = (t2661 * 0.25_f32);
                            t2667 = (t2662 * 0.25_f32);
                            t2668 = (t2663 * 0.25_f32);
                            t2669 = (t2642 * t2642);
                            t2670 = (t2669 * 0.078125_f32);
                            t2671 = (2.5_f32 - t2670);
                            t2672 = (t1944 * t2671);
                            t2673 = (t1942 * t2671);
                            t2674 = (t1940 * t2671);
                            t2675 = (axis[0] * t1959);
                            t2676 = (axis[1] * t1959);
                            t2677 = (axis[2] * t1959);
                            t2678 = (t2675 + origin[0]);
                            t2679 = (t2676 + origin[1]);
                            t2680 = (t2677 + origin[2]);
                            t2681 = (t2672 + t2678);
                            t2682 = (t2673 + t2679);
                            t2683 = (t2674 + t2680);
                            t2684 = (t2681 - t2666);
                            t2685 = (t2682 - t2667);
                            t2686 = (t2683 - t2668);
                            t2687 = v.param(104);
                            geometry_contact(
                                v,
                                w,
                                "plane",
                                [t2684, t2685, t2686],
                                Some([t2661, t2662, t2663]),
                                Response {
                                    thickness: 0.25_f32,
                                    friction: t2687,
                                    bounce: 0.30000001192092896_f32,
                                    correction: 0.029999999329447746_f32,
                                },
                                2,
                            );
                        }
                    }
                    t2700 = (axis[0] * t2641);
                    t2701 = (axis[1] * t2641);
                    t2702 = (axis[2] * t2641);
                    t2703 = (t1944 * 0.2982749938964844_f32);
                    t2704 = (t1942 * 0.2982749938964844_f32);
                    t2705 = (t1940 * 0.2982749938964844_f32);
                    t2706 = (axis[0] * 0.954479992389679_f32);
                    t2707 = (axis[1] * 0.954479992389679_f32);
                    t2708 = (axis[2] * 0.954479992389679_f32);
                    t2709 = (t2706 - t2703);
                    t2710 = (t2707 - t2704);
                    t2711 = (t2708 - t2705);
                    t2712 = (t2709 * t2642);
                    t2713 = (t2710 * t2642);
                    t2714 = (t2711 * t2642);
                    t2715 = (t2700 + t2712);
                    t2716 = (t2701 + t2713);
                    t2717 = (t2702 + t2714);
                    t2718 = (t2715 * 0.5_f32);
                    t2719 = (t2716 * 0.5_f32);
                    t2720 = (t2717 * 0.5_f32);
                    t2721 = (t2642 * t2642);
                    t2722 = (t2721 * 0.078125_f32);
                    t2723 = (3.299999952316284_f32 - t2722);
                    t2724 = !(t1959 > 8.0_f32);
                    if t2724 {
                        t2725 = !(t2723 > t1955);
                        if t2725 {
                            t2726 = !(2.0_f32 > t1955);
                            if t2726 {
                            } else {
                                t2727 = !(t1950 > -6.0_f32);
                                if t2727 {
                                } else {
                                    t2728 = !(6.0_f32 > t1950);
                                    if t2728 {
                                    } else {
                                        t2729 = (axis[0] * 8.0_f32);
                                        t2730 = (axis[1] * 8.0_f32);
                                        t2731 = (axis[2] * 8.0_f32);
                                        t2732 = (t2729 + origin[0]);
                                        t2733 = (t2730 + origin[1]);
                                        t2734 = (t2731 + origin[2]);
                                        geometry_contact(
                                            v,
                                            w,
                                            "plane",
                                            [t2732, t2733, t2734],
                                            Some([axis[0], axis[1], axis[2]]),
                                            Response {
                                                thickness: 0.4000000059604645_f32,
                                                friction: 1.0_f32,
                                                bounce: 1.5_f32,
                                                correction: 1.0_f32,
                                            },
                                            0,
                                        );
                                    }
                                }
                                t2747 = (axis[0] * 8.0_f32);
                                t2748 = (axis[1] * 8.0_f32);
                                t2749 = (axis[2] * 8.0_f32);
                                t2750 = (t1933 * 6.0_f32);
                                t2751 = (t1934 * 6.0_f32);
                                t2752 = (t1935 * 6.0_f32);
                                t2753 = (origin[0] - t2750);
                                t2754 = (origin[1] - t2751);
                                t2755 = (origin[2] - t2752);
                                t2756 = (t2747 + t2753);
                                t2757 = (t2748 + t2754);
                                t2758 = (t2749 + t2755);
                                geometry_contact(
                                    v,
                                    w,
                                    "line",
                                    [t2756, t2757, t2758],
                                    Some([t1944, t1942, t1940]),
                                    Response {
                                        thickness: 0.4000000059604645_f32,
                                        friction: 1.0_f32,
                                        bounce: 1.5_f32,
                                        correction: 1.0_f32,
                                    },
                                    0,
                                );
                                t2759 = (axis[0] * 8.0_f32);
                                t2760 = (axis[1] * 8.0_f32);
                                t2761 = (axis[2] * 8.0_f32);
                                t2762 = (t1933 * 6.0_f32);
                                t2763 = (t1934 * 6.0_f32);
                                t2764 = (t1935 * 6.0_f32);
                                t2765 = (t2762 + origin[0]);
                                t2766 = (t2763 + origin[1]);
                                t2767 = (t2764 + origin[2]);
                                t2768 = (t2759 + t2765);
                                t2769 = (t2760 + t2766);
                                t2770 = (t2761 + t2767);
                                geometry_contact(
                                    v,
                                    w,
                                    "line",
                                    [t2768, t2769, t2770],
                                    Some([t1944, t1942, t1940]),
                                    Response {
                                        thickness: 0.4000000059604645_f32,
                                        friction: 1.0_f32,
                                        bounce: 1.5_f32,
                                        correction: 1.0_f32,
                                    },
                                    0,
                                );
                            }
                        } else {
                            t2777 = (2.4000000953674316_f32 - t2722);
                            t2778 = !(t1955 > t2777);
                            if t2778 {
                                t2779 = !(2.0_f32 > t1955);
                                if t2779 {
                                } else {
                                    t2780 = !(t1950 > -6.0_f32);
                                    if t2780 {
                                    } else {
                                        t2781 = !(6.0_f32 > t1950);
                                        if t2781 {
                                        } else {
                                            t2782 = (axis[0] * 8.0_f32);
                                            t2783 = (axis[1] * 8.0_f32);
                                            t2784 = (axis[2] * 8.0_f32);
                                            t2785 = (t2782 + origin[0]);
                                            t2786 = (t2783 + origin[1]);
                                            t2787 = (t2784 + origin[2]);
                                            geometry_contact(
                                                v,
                                                w,
                                                "plane",
                                                [t2785, t2786, t2787],
                                                Some([axis[0], axis[1], axis[2]]),
                                                Response {
                                                    thickness: 0.4000000059604645_f32,
                                                    friction: 1.0_f32,
                                                    bounce: 1.5_f32,
                                                    correction: 1.0_f32,
                                                },
                                                0,
                                            );
                                        }
                                    }
                                    t2800 = (axis[0] * 8.0_f32);
                                    t2801 = (axis[1] * 8.0_f32);
                                    t2802 = (axis[2] * 8.0_f32);
                                    t2803 = (t1933 * 6.0_f32);
                                    t2804 = (t1934 * 6.0_f32);
                                    t2805 = (t1935 * 6.0_f32);
                                    t2806 = (origin[0] - t2803);
                                    t2807 = (origin[1] - t2804);
                                    t2808 = (origin[2] - t2805);
                                    t2809 = (t2800 + t2806);
                                    t2810 = (t2801 + t2807);
                                    t2811 = (t2802 + t2808);
                                    geometry_contact(
                                        v,
                                        w,
                                        "line",
                                        [t2809, t2810, t2811],
                                        Some([t1944, t1942, t1940]),
                                        Response {
                                            thickness: 0.4000000059604645_f32,
                                            friction: 1.0_f32,
                                            bounce: 1.5_f32,
                                            correction: 1.0_f32,
                                        },
                                        0,
                                    );
                                    t2812 = (axis[0] * 8.0_f32);
                                    t2813 = (axis[1] * 8.0_f32);
                                    t2814 = (axis[2] * 8.0_f32);
                                    t2815 = (t1933 * 6.0_f32);
                                    t2816 = (t1934 * 6.0_f32);
                                    t2817 = (t1935 * 6.0_f32);
                                    t2818 = (t2815 + origin[0]);
                                    t2819 = (t2816 + origin[1]);
                                    t2820 = (t2817 + origin[2]);
                                    t2821 = (t2812 + t2818);
                                    t2822 = (t2813 + t2819);
                                    t2823 = (t2814 + t2820);
                                    geometry_contact(
                                        v,
                                        w,
                                        "line",
                                        [t2821, t2822, t2823],
                                        Some([t1944, t1942, t1940]),
                                        Response {
                                            thickness: 0.4000000059604645_f32,
                                            friction: 1.0_f32,
                                            bounce: 1.5_f32,
                                            correction: 1.0_f32,
                                        },
                                        0,
                                    );
                                }
                            } else {
                                t2830 = (t1933 * 6.0_f32);
                                t2831 = (t1934 * 6.0_f32);
                                t2832 = (t1935 * 6.0_f32);
                                t2833 = (t2830 + origin[0]);
                                t2834 = (t2831 + origin[1]);
                                t2835 = (t2832 + origin[2]);
                                geometry_contact(
                                    v,
                                    w,
                                    "plane",
                                    [t2833, t2834, t2835],
                                    Some([t1933, t1934, t1935]),
                                    Response {
                                        thickness: 0.4000000059604645_f32,
                                        friction: 1.0_f32,
                                        bounce: 1.5_f32,
                                        correction: 1.0_f32,
                                    },
                                    0,
                                );
                                t2836 = (t1933 * 6.0_f32);
                                t2837 = (t1934 * 6.0_f32);
                                t2838 = (t1935 * 6.0_f32);
                                t2839 = (origin[0] - t2836);
                                t2840 = (origin[1] - t2837);
                                t2841 = (origin[2] - t2838);
                                geometry_contact(
                                    v,
                                    w,
                                    "plane",
                                    [t2839, t2840, t2841],
                                    Some([t1933, t1934, t1935]),
                                    Response {
                                        thickness: 0.4000000059604645_f32,
                                        friction: 1.0_f32,
                                        bounce: 1.5_f32,
                                        correction: 1.0_f32,
                                    },
                                    0,
                                );
                            }
                        }
                        t2854 = (2.4000000953674316_f32 - t2722);
                        t2855 = (t1944 * t2854);
                        t2856 = (t1942 * t2854);
                        t2857 = (t1940 * t2854);
                        t2858 = (axis[0] * t1959);
                        t2859 = (axis[1] * t1959);
                        t2860 = (axis[2] * t1959);
                        t2861 = (t1933 * 6.0_f32);
                        t2862 = (t1934 * 6.0_f32);
                        t2863 = (t1935 * 6.0_f32);
                        t2864 = (origin[0] - t2861);
                        t2865 = (origin[1] - t2862);
                        t2866 = (origin[2] - t2863);
                        t2867 = (t2858 + t2864);
                        t2868 = (t2859 + t2865);
                        t2869 = (t2860 + t2866);
                        t2870 = (t2855 + t2867);
                        t2871 = (t2856 + t2868);
                        t2872 = (t2857 + t2869);
                        geometry_contact(
                            v,
                            w,
                            "line",
                            [t2870, t2871, t2872],
                            Some([t2718, t2719, t2720]),
                            Response {
                                thickness: 0.4000000059604645_f32,
                                friction: 1.0_f32,
                                bounce: 1.5_f32,
                                correction: 1.0_f32,
                            },
                            0,
                        );
                        t2873 = (t1944 * t2854);
                        t2874 = (t1942 * t2854);
                        t2875 = (t1940 * t2854);
                        t2876 = (axis[0] * t1959);
                        t2877 = (axis[1] * t1959);
                        t2878 = (axis[2] * t1959);
                        t2879 = (t1933 * 6.0_f32);
                        t2880 = (t1934 * 6.0_f32);
                        t2881 = (t1935 * 6.0_f32);
                        t2882 = (t2879 + origin[0]);
                        t2883 = (t2880 + origin[1]);
                        t2884 = (t2881 + origin[2]);
                        t2885 = (t2876 + t2882);
                        t2886 = (t2877 + t2883);
                        t2887 = (t2878 + t2884);
                        t2888 = (t2873 + t2885);
                        t2889 = (t2874 + t2886);
                        t2890 = (t2875 + t2887);
                        geometry_contact(
                            v,
                            w,
                            "line",
                            [t2888, t2889, t2890],
                            Some([t2718, t2719, t2720]),
                            Response {
                                thickness: 0.4000000059604645_f32,
                                friction: 1.0_f32,
                                bounce: 1.5_f32,
                                correction: 1.0_f32,
                            },
                            0,
                        );
                    } else {
                        t2891 = !(t2723 > t1955);
                        if t2891 {
                        } else {
                            t2892 = (t1933 * 6.0_f32);
                            t2893 = (t1934 * 6.0_f32);
                            t2894 = (t1935 * 6.0_f32);
                            t2895 = (t2892 + origin[0]);
                            t2896 = (t2893 + origin[1]);
                            t2897 = (t2894 + origin[2]);
                            geometry_contact(
                                v,
                                w,
                                "plane",
                                [t2895, t2896, t2897],
                                Some([t1933, t1934, t1935]),
                                Response {
                                    thickness: 0.4000000059604645_f32,
                                    friction: 1.0_f32,
                                    bounce: 1.5_f32,
                                    correction: 1.0_f32,
                                },
                                0,
                            );
                            t2898 = (t1933 * 6.0_f32);
                            t2899 = (t1934 * 6.0_f32);
                            t2900 = (t1935 * 6.0_f32);
                            t2901 = (origin[0] - t2898);
                            t2902 = (origin[1] - t2899);
                            t2903 = (origin[2] - t2900);
                            geometry_contact(
                                v,
                                w,
                                "plane",
                                [t2901, t2902, t2903],
                                Some([t1933, t1934, t1935]),
                                Response {
                                    thickness: 0.4000000059604645_f32,
                                    friction: 1.0_f32,
                                    bounce: 1.5_f32,
                                    correction: 1.0_f32,
                                },
                                0,
                            );
                        }
                    }
                    t2918 = (t1944 * t2723);
                    t2919 = (t1942 * t2723);
                    t2920 = (t1940 * t2723);
                    t2921 = (axis[0] * t1959);
                    t2922 = (axis[1] * t1959);
                    t2923 = (axis[2] * t1959);
                    t2924 = (t1933 * 6.0_f32);
                    t2925 = (t1934 * 6.0_f32);
                    t2926 = (t1935 * 6.0_f32);
                    t2927 = (origin[0] - t2924);
                    t2928 = (origin[1] - t2925);
                    t2929 = (origin[2] - t2926);
                    t2930 = (t2921 + t2927);
                    t2931 = (t2922 + t2928);
                    t2932 = (t2923 + t2929);
                    t2933 = (t2918 + t2930);
                    t2934 = (t2919 + t2931);
                    t2935 = (t2920 + t2932);
                    geometry_contact(
                        v,
                        w,
                        "line",
                        [t2933, t2934, t2935],
                        Some([t2718, t2719, t2720]),
                        Response {
                            thickness: 0.4000000059604645_f32,
                            friction: 1.0_f32,
                            bounce: 1.5_f32,
                            correction: 1.0_f32,
                        },
                        0,
                    );
                    t2936 = (t1944 * t2723);
                    t2937 = (t1942 * t2723);
                    t2938 = (t1940 * t2723);
                    t2939 = (axis[0] * t1959);
                    t2940 = (axis[1] * t1959);
                    t2941 = (axis[2] * t1959);
                    t2942 = (t1933 * 6.0_f32);
                    t2943 = (t1934 * 6.0_f32);
                    t2944 = (t1935 * 6.0_f32);
                    t2945 = (t2942 + origin[0]);
                    t2946 = (t2943 + origin[1]);
                    t2947 = (t2944 + origin[2]);
                    t2948 = (t2939 + t2945);
                    t2949 = (t2940 + t2946);
                    t2950 = (t2941 + t2947);
                    t2951 = (t2936 + t2948);
                    t2952 = (t2937 + t2949);
                    t2953 = (t2938 + t2950);
                    geometry_contact(
                        v,
                        w,
                        "line",
                        [t2951, t2952, t2953],
                        Some([t2718, t2719, t2720]),
                        Response {
                            thickness: 0.4000000059604645_f32,
                            friction: 1.0_f32,
                            bounce: 1.5_f32,
                            correction: 1.0_f32,
                        },
                        0,
                    );
                }
            } else {
                t2962 = (axis[0] * 0.2982749938964844_f32);
                t2963 = (axis[1] * 0.2982749938964844_f32);
                t2964 = (axis[2] * 0.2982749938964844_f32);
                t2965 = (t1944 * 0.954479992389679_f32);
                t2966 = (t1942 * 0.954479992389679_f32);
                t2967 = (t1940 * 0.954479992389679_f32);
                t2968 = (t2962 + t2965);
                t2969 = (t2963 + t2966);
                t2970 = (t2964 + t2967);
                t2971 = !(t1950 > -6.0_f32);
                if t2971 {
                } else {
                    t2972 = !(6.0_f32 > t1950);
                    if t2972 {
                    } else {
                        t2973 = (t2968 * 0.25_f32);
                        t2974 = (t2969 * 0.25_f32);
                        t2975 = (t2970 * 0.25_f32);
                        t2976 = (axis[0] * 16.0_f32);
                        t2977 = (axis[1] * 16.0_f32);
                        t2978 = (axis[2] * 16.0_f32);
                        t2979 = (t2976 + origin[0]);
                        t2980 = (t2977 + origin[1]);
                        t2981 = (t2978 + origin[2]);
                        t2982 = (t2979 - t2973);
                        t2983 = (t2980 - t2974);
                        t2984 = (t2981 - t2975);
                        t2985 = v.param(104);
                        geometry_contact(
                            v,
                            w,
                            "plane",
                            [t2982, t2983, t2984],
                            Some([t2968, t2969, t2970]),
                            Response {
                                thickness: 0.25_f32,
                                friction: t2985,
                                bounce: 0.30000001192092896_f32,
                                correction: 0.029999999329447746_f32,
                            },
                            2,
                        );
                    }
                }
                t2992 = (t1959 - 16.0_f32);
                t2993 = (t2992 * 0.3125_f32);
                t2994 = (t2993 + t1955);
                t2995 = !(0.800000011920929_f32 > t2994);
                if t2995 {
                } else {
                    t2996 = (t1933 * 6.0_f32);
                    t2997 = (t1934 * 6.0_f32);
                    t2998 = (t1935 * 6.0_f32);
                    t2999 = (t2996 + origin[0]);
                    t3000 = (t2997 + origin[1]);
                    t3001 = (t2998 + origin[2]);
                    geometry_contact(
                        v,
                        w,
                        "plane",
                        [t2999, t3000, t3001],
                        Some([t1933, t1934, t1935]),
                        Response {
                            thickness: 0.4000000059604645_f32,
                            friction: 1.0_f32,
                            bounce: 1.5_f32,
                            correction: 1.0_f32,
                        },
                        0,
                    );
                    t3002 = (t1933 * 6.0_f32);
                    t3003 = (t1934 * 6.0_f32);
                    t3004 = (t1935 * 6.0_f32);
                    t3005 = (origin[0] - t3002);
                    t3006 = (origin[1] - t3003);
                    t3007 = (origin[2] - t3004);
                    geometry_contact(
                        v,
                        w,
                        "plane",
                        [t3005, t3006, t3007],
                        Some([t1933, t1934, t1935]),
                        Response {
                            thickness: 0.4000000059604645_f32,
                            friction: 1.0_f32,
                            bounce: 1.5_f32,
                            correction: 1.0_f32,
                        },
                        0,
                    );
                }
                t3011 = (axis[0] * 8.0_f32);
                t3012 = (axis[1] * 8.0_f32);
                t3013 = (axis[2] * 8.0_f32);
                t3014 = (t1944 * 3.0_f32);
                t3015 = (t1942 * 3.0_f32);
                t3016 = (t1940 * 3.0_f32);
                t3017 = (t3014 - t3011);
                t3018 = (t3015 - t3012);
                t3019 = (t3016 - t3013);
                t3020 = (t1944 * 0.800000011920929_f32);
                t3021 = (t1942 * 0.800000011920929_f32);
                t3022 = (t1940 * 0.800000011920929_f32);
                t3023 = (axis[0] * 16.0_f32);
                t3024 = (axis[1] * 16.0_f32);
                t3025 = (axis[2] * 16.0_f32);
                t3026 = (t1933 * 6.0_f32);
                t3027 = (t1934 * 6.0_f32);
                t3028 = (t1935 * 6.0_f32);
                t3029 = (origin[0] - t3026);
                t3030 = (origin[1] - t3027);
                t3031 = (origin[2] - t3028);
                t3032 = (t3023 + t3029);
                t3033 = (t3024 + t3030);
                t3034 = (t3025 + t3031);
                t3035 = (t3020 + t3032);
                t3036 = (t3021 + t3033);
                t3037 = (t3022 + t3034);
                geometry_contact(
                    v,
                    w,
                    "line",
                    [t3035, t3036, t3037],
                    Some([t3017, t3018, t3019]),
                    Response {
                        thickness: 0.4000000059604645_f32,
                        friction: 1.0_f32,
                        bounce: 1.5_f32,
                        correction: 1.0_f32,
                    },
                    0,
                );
                t3038 = (axis[0] * 8.0_f32);
                t3039 = (axis[1] * 8.0_f32);
                t3040 = (axis[2] * 8.0_f32);
                t3041 = (t1944 * 3.0_f32);
                t3042 = (t1942 * 3.0_f32);
                t3043 = (t1940 * 3.0_f32);
                t3044 = (t3041 - t3038);
                t3045 = (t3042 - t3039);
                t3046 = (t3043 - t3040);
                t3047 = (t1944 * 0.800000011920929_f32);
                t3048 = (t1942 * 0.800000011920929_f32);
                t3049 = (t1940 * 0.800000011920929_f32);
                t3050 = (axis[0] * 16.0_f32);
                t3051 = (axis[1] * 16.0_f32);
                t3052 = (axis[2] * 16.0_f32);
                t3053 = (t1933 * 6.0_f32);
                t3054 = (t1934 * 6.0_f32);
                t3055 = (t1935 * 6.0_f32);
                t3056 = (t3053 + origin[0]);
                t3057 = (t3054 + origin[1]);
                t3058 = (t3055 + origin[2]);
                t3059 = (t3050 + t3056);
                t3060 = (t3051 + t3057);
                t3061 = (t3052 + t3058);
                t3062 = (t3047 + t3059);
                t3063 = (t3048 + t3060);
                t3064 = (t3049 + t3061);
                geometry_contact(
                    v,
                    w,
                    "line",
                    [t3062, t3063, t3064],
                    Some([t3044, t3045, t3046]),
                    Response {
                        thickness: 0.4000000059604645_f32,
                        friction: 1.0_f32,
                        bounce: 1.5_f32,
                        correction: 1.0_f32,
                    },
                    0,
                );
            }
        } else {
            t3073 = (t1944 * 0.44999998807907104_f32);
            t3074 = (t1942 * 0.44999998807907104_f32);
            t3075 = (t1940 * 0.44999998807907104_f32);
            t3076 = (axis[0] * 20.0_f32);
            t3077 = (axis[1] * 20.0_f32);
            t3078 = (axis[2] * 20.0_f32);
            t3079 = (t1933 * 6.0_f32);
            t3080 = (t1934 * 6.0_f32);
            t3081 = (t1935 * 6.0_f32);
            t3082 = (origin[0] - t3079);
            t3083 = (origin[1] - t3080);
            t3084 = (origin[2] - t3081);
            t3085 = (t3076 + t3082);
            t3086 = (t3077 + t3083);
            t3087 = (t3078 + t3084);
            t3088 = (t3085 - t3073);
            t3089 = (t3086 - t3074);
            t3090 = (t3087 - t3075);
            geometry_contact(
                v,
                w,
                "point",
                [t3088, t3089, t3090],
                None,
                Response {
                    thickness: 0.4000000059604645_f32,
                    friction: 1.0_f32,
                    bounce: 1.5_f32,
                    correction: 1.0_f32,
                },
                0,
            );
            t3091 = (t1944 * 0.44999998807907104_f32);
            t3092 = (t1942 * 0.44999998807907104_f32);
            t3093 = (t1940 * 0.44999998807907104_f32);
            t3094 = (axis[0] * 20.0_f32);
            t3095 = (axis[1] * 20.0_f32);
            t3096 = (axis[2] * 20.0_f32);
            t3097 = (t1933 * 6.0_f32);
            t3098 = (t1934 * 6.0_f32);
            t3099 = (t1935 * 6.0_f32);
            t3100 = (t3097 + origin[0]);
            t3101 = (t3098 + origin[1]);
            t3102 = (t3099 + origin[2]);
            t3103 = (t3094 + t3100);
            t3104 = (t3095 + t3101);
            t3105 = (t3096 + t3102);
            t3106 = (t3103 - t3091);
            t3107 = (t3104 - t3092);
            t3108 = (t3105 - t3093);
            geometry_contact(
                v,
                w,
                "point",
                [t3106, t3107, t3108],
                None,
                Response {
                    thickness: 0.4000000059604645_f32,
                    friction: 1.0_f32,
                    bounce: 1.5_f32,
                    correction: 1.0_f32,
                },
                0,
            );
        }
    }
    return;
}
fn kind_18(v: &mut Vehicle, w: &mut World, origin: V3, axis: V3, scratch: &mut V3) {
    let mut t3117: f32 = 0.0;
    let mut t3118: f32 = 0.0;
    let mut t3119: f32 = 0.0;
    let mut t3123: f32 = 0.0;
    let mut t3124: f32 = 0.0;
    let mut t3125: f32 = 0.0;
    let mut t3126: f32 = 0.0;
    let mut t3127: f32 = 0.0;
    let mut t3128: f32 = 0.0;
    let mut t3129: bool = false;
    let mut t3130: f32 = 0.0;
    let mut t3131: f32 = 0.0;
    let mut t3132: f32 = 0.0;
    let mut t3133: f32 = 0.0;
    let mut t3134: f32 = 0.0;
    let mut t3135: f32 = 0.0;
    let mut t3136: f32 = 0.0;
    let mut t3137: f32 = 0.0;
    let mut t3138: f32 = 0.0;
    let mut t3139: f32 = 0.0;
    let mut t3140: f32 = 0.0;
    let mut t3141: f32 = 0.0;
    let mut t3142: f32 = 0.0;
    let mut t3143: f32 = 0.0;
    let mut t3144: f32 = 0.0;
    let mut t3145: f32 = 0.0;
    let mut t3146: f32 = 0.0;
    let mut t3147: f32 = 0.0;
    let mut t3148: f32 = 0.0;
    let mut t3149: f32 = 0.0;
    let mut t3150: f32 = 0.0;
    let mut t3151: f32 = 0.0;
    let mut t3152: f32 = 0.0;
    let mut t3153: f32 = 0.0;
    let mut t3154: f32 = 0.0;
    let mut t3155: f32 = 0.0;
    let mut t3156: f32 = 0.0;
    let mut t3157: f32 = 0.0;
    let mut t3158: f32 = 0.0;
    let mut t3159: f32 = 0.0;
    let mut t3160: f32 = 0.0;
    let mut t3161: f32 = 0.0;
    let mut t3162: f32 = 0.0;
    let mut t3163: f32 = 0.0;
    let mut t3164: f32 = 0.0;
    let mut t3165: f32 = 0.0;
    let mut t3166: f32 = 0.0;
    let mut t3167: f32 = 0.0;
    let mut t3168: f32 = 0.0;
    let mut t3169: f32 = 0.0;
    let mut t3170: bool = false;
    let mut t3171: bool = false;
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
    let mut t3172: bool = false;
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
    let mut t3658: bool = false;
    let mut t3173: bool = false;
    let mut t3549: bool = false;
    let mut t3558: bool = false;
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
    let mut t3174: bool = false;
    let mut t3346: bool = false;
    let mut t3355: bool = false;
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
    let mut t3550: bool = false;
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
    let mut t3175: bool = false;
    let mut t3294: bool = false;
    let mut t3303: bool = false;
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
    let mut t3347: bool = false;
    let mut t3356: bool = false;
    let mut t3419: bool = false;
    let mut t3551: f32 = 0.0;
    let mut t3552: f32 = 0.0;
    let mut t3553: f32 = 0.0;
    let mut t3554: f32 = 0.0;
    let mut t3555: f32 = 0.0;
    let mut t3556: f32 = 0.0;
    let mut t3557: f32 = 0.0;
    let mut t3176: f32 = 0.0;
    let mut t3177: f32 = 0.0;
    let mut t3178: f32 = 0.0;
    let mut t3179: f32 = 0.0;
    let mut t3180: f32 = 0.0;
    let mut t3181: f32 = 0.0;
    let mut t3182: f32 = 0.0;
    let mut t3183: f32 = 0.0;
    let mut t3184: f32 = 0.0;
    let mut t3185: f32 = 0.0;
    let mut t3186: f32 = 0.0;
    let mut t3187: f32 = 0.0;
    let mut t3188: f32 = 0.0;
    let mut t3189: f32 = 0.0;
    let mut t3190: f32 = 0.0;
    let mut t3191: f32 = 0.0;
    let mut t3192: f32 = 0.0;
    let mut t3193: f32 = 0.0;
    let mut t3194: f32 = 0.0;
    let mut t3195: f32 = 0.0;
    let mut t3196: f32 = 0.0;
    let mut t3197: f32 = 0.0;
    let mut t3198: f32 = 0.0;
    let mut t3199: f32 = 0.0;
    let mut t3200: f32 = 0.0;
    let mut t3201: f32 = 0.0;
    let mut t3202: f32 = 0.0;
    let mut t3203: f32 = 0.0;
    let mut t3204: f32 = 0.0;
    let mut t3205: f32 = 0.0;
    let mut t3206: f32 = 0.0;
    let mut t3207: f32 = 0.0;
    let mut t3208: f32 = 0.0;
    let mut t3209: f32 = 0.0;
    let mut t3210: f32 = 0.0;
    let mut t3211: f32 = 0.0;
    let mut t3212: f32 = 0.0;
    let mut t3213: f32 = 0.0;
    let mut t3214: f32 = 0.0;
    let mut t3215: f32 = 0.0;
    let mut t3216: f32 = 0.0;
    let mut t3217: f32 = 0.0;
    let mut t3218: f32 = 0.0;
    let mut t3219: f32 = 0.0;
    let mut t3220: f32 = 0.0;
    let mut t3221: f32 = 0.0;
    let mut t3222: f32 = 0.0;
    let mut t3223: f32 = 0.0;
    let mut t3224: f32 = 0.0;
    let mut t3225: f32 = 0.0;
    let mut t3226: f32 = 0.0;
    let mut t3227: f32 = 0.0;
    let mut t3228: f32 = 0.0;
    let mut t3229: f32 = 0.0;
    let mut t3230: f32 = 0.0;
    let mut t3231: f32 = 0.0;
    let mut t3232: f32 = 0.0;
    let mut t3233: f32 = 0.0;
    let mut t3234: f32 = 0.0;
    let mut t3235: f32 = 0.0;
    let mut t3236: f32 = 0.0;
    let mut t3237: f32 = 0.0;
    let mut t3238: f32 = 0.0;
    let mut t3239: f32 = 0.0;
    let mut t3240: f32 = 0.0;
    let mut t3241: f32 = 0.0;
    let mut t3242: f32 = 0.0;
    let mut t3243: f32 = 0.0;
    let mut t3244: f32 = 0.0;
    let mut t3245: f32 = 0.0;
    let mut t3246: f32 = 0.0;
    let mut t3247: f32 = 0.0;
    let mut t3248: f32 = 0.0;
    let mut t3249: f32 = 0.0;
    let mut t3250: f32 = 0.0;
    let mut t3251: f32 = 0.0;
    let mut t3252: f32 = 0.0;
    let mut t3253: f32 = 0.0;
    let mut t3254: f32 = 0.0;
    let mut t3255: f32 = 0.0;
    let mut t3256: f32 = 0.0;
    let mut t3257: f32 = 0.0;
    let mut t3258: f32 = 0.0;
    let mut t3259: f32 = 0.0;
    let mut t3260: f32 = 0.0;
    let mut t3261: f32 = 0.0;
    let mut t3262: f32 = 0.0;
    let mut t3263: f32 = 0.0;
    let mut t3264: f32 = 0.0;
    let mut t3265: f32 = 0.0;
    let mut t3266: f32 = 0.0;
    let mut t3267: f32 = 0.0;
    let mut t3268: f32 = 0.0;
    let mut t3269: bool = false;
    let mut t3295: bool = false;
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
    let mut t3348: f32 = 0.0;
    let mut t3349: f32 = 0.0;
    let mut t3350: f32 = 0.0;
    let mut t3351: f32 = 0.0;
    let mut t3352: f32 = 0.0;
    let mut t3353: f32 = 0.0;
    let mut t3354: f32 = 0.0;
    let mut t3357: bool = false;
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
    let mut t3420: bool = false;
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
    let mut t3270: f32 = 0.0;
    let mut t3271: f32 = 0.0;
    let mut t3272: f32 = 0.0;
    let mut t3273: f32 = 0.0;
    let mut t3274: f32 = 0.0;
    let mut t3275: f32 = 0.0;
    let mut t3276: f32 = 0.0;
    let mut t3277: f32 = 0.0;
    let mut t3278: f32 = 0.0;
    let mut t3279: f32 = 0.0;
    let mut t3280: f32 = 0.0;
    let mut t3281: f32 = 0.0;
    let mut t3296: f32 = 0.0;
    let mut t3297: f32 = 0.0;
    let mut t3298: f32 = 0.0;
    let mut t3299: f32 = 0.0;
    let mut t3300: f32 = 0.0;
    let mut t3301: f32 = 0.0;
    let mut t3302: f32 = 0.0;
    let mut t3358: bool = false;
    let mut t3421: bool = false;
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
    let mut t3422: bool = false;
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
    t3117 = (v.state.vec(0x58)[0] - origin[0]);
    t3118 = (v.state.vec(0x58)[1] - origin[1]);
    t3119 = (v.state.vec(0x58)[2] - origin[2]);
    t3123 = (t3117 * t3117);
    t3124 = (t3119 * t3119);
    t3125 = (t3123 + t3124);
    t3126 = v.param(24);
    t3127 = (t3126 + 21.0_f32);
    t3128 = (t3127 * t3127);
    t3129 = !(t3128 > t3125);
    if t3129 {
    } else {
        scratch[0] = axis[0];
        scratch[1] = axis[1];
        scratch[2] = axis[2];
        t3130 = (axis[1] * 0.0_f32);
        t3131 = (axis[0] * 0.0_f32);
        t3132 = (axis[2] * 0.0_f32);
        t3133 = (axis[2] - t3130);
        t3134 = (t3130 - axis[0]);
        t3135 = (t3131 - t3132);
        t3136 = (t3133 * t3133);
        t3137 = (t3135 * t3135);
        t3138 = (t3137 + t3136);
        t3139 = (t3134 * t3134);
        t3140 = (t3138 + t3139);
        t3141 = sqrt(t3140);
        t3142 = (t3141 + 0.0010000000474974513_f32);
        t3143 = (t3133 / t3142);
        t3144 = (t3135 / t3142);
        t3145 = (t3134 / t3142);
        t3146 = (t3143 * axis[1]);
        t3147 = (t3143 * axis[2]);
        t3148 = (t3145 * axis[1]);
        t3149 = (t3144 * axis[0]);
        t3150 = (t3149 - t3146);
        t3151 = (t3145 * axis[0]);
        t3152 = (t3147 - t3151);
        t3153 = (t3144 * axis[2]);
        t3154 = (t3148 - t3153);
        t3155 = (t3118 * t3144);
        t3156 = (t3117 * t3143);
        t3157 = (t3155 + t3156);
        t3158 = (t3119 * t3145);
        t3159 = (t3118 * t3152);
        t3160 = (t3157 + t3158);
        t3161 = (t3117 * t3154);
        t3162 = (t3159 + t3161);
        t3163 = (t3119 * t3150);
        t3164 = (t3162 + t3163);
        t3165 = (t3118 * axis[1]);
        t3166 = (t3119 * axis[2]);
        t3167 = (t3117 * axis[0]);
        t3168 = (t3167 + t3165);
        t3169 = (t3168 + t3166);
        t3170 = !(t3169 > 20.0_f32);
        if t3170 {
            t3171 = !(t3169 > 16.0_f32);
            if t3171 {
                t3172 = !(t3169 > 8.0_f32);
                if t3172 {
                    t3173 = !(t3169 > -8.0_f32);
                    if t3173 {
                        t3174 = !(t3169 > -16.0_f32);
                        if t3174 {
                            t3175 = !(t3169 > -20.0_f32);
                            if t3175 {
                                t3176 = (t3154 * 0.44999998807907104_f32);
                                t3177 = (t3152 * 0.44999998807907104_f32);
                                t3178 = (t3150 * 0.44999998807907104_f32);
                                t3179 = (axis[0] * 20.0_f32);
                                t3180 = (axis[1] * 20.0_f32);
                                t3181 = (axis[2] * 20.0_f32);
                                t3182 = (t3143 * 6.0_f32);
                                t3183 = (t3144 * 6.0_f32);
                                t3184 = (t3145 * 6.0_f32);
                                t3185 = (origin[0] - t3182);
                                t3186 = (origin[1] - t3183);
                                t3187 = (origin[2] - t3184);
                                t3188 = (t3185 - t3179);
                                t3189 = (t3186 - t3180);
                                t3190 = (t3187 - t3181);
                                t3191 = (t3188 - t3176);
                                t3192 = (t3189 - t3177);
                                t3193 = (t3190 - t3178);
                                geometry_contact(
                                    v,
                                    w,
                                    "point",
                                    [t3191, t3192, t3193],
                                    None,
                                    Response {
                                        thickness: 0.4000000059604645_f32,
                                        friction: 1.0_f32,
                                        bounce: 1.5_f32,
                                        correction: 1.0_f32,
                                    },
                                    0,
                                );
                                t3194 = (t3154 * 0.44999998807907104_f32);
                                t3195 = (t3152 * 0.44999998807907104_f32);
                                t3196 = (t3150 * 0.44999998807907104_f32);
                                t3197 = (axis[0] * 20.0_f32);
                                t3198 = (axis[1] * 20.0_f32);
                                t3199 = (axis[2] * 20.0_f32);
                                t3200 = (t3143 * 6.0_f32);
                                t3201 = (t3144 * 6.0_f32);
                                t3202 = (t3145 * 6.0_f32);
                                t3203 = (t3200 + origin[0]);
                                t3204 = (t3201 + origin[1]);
                                t3205 = (t3202 + origin[2]);
                                t3206 = (t3203 - t3197);
                                t3207 = (t3204 - t3198);
                                t3208 = (t3205 - t3199);
                                t3209 = (t3206 - t3194);
                                t3210 = (t3207 - t3195);
                                t3211 = (t3208 - t3196);
                                geometry_contact(
                                    v,
                                    w,
                                    "point",
                                    [t3209, t3210, t3211],
                                    None,
                                    Response {
                                        thickness: 0.4000000059604645_f32,
                                        friction: 1.0_f32,
                                        bounce: 1.5_f32,
                                        correction: 1.0_f32,
                                    },
                                    0,
                                );
                            } else {
                                t3212 = (axis[0] * 8.0_f32);
                                t3213 = (axis[1] * 8.0_f32);
                                t3214 = (axis[2] * 8.0_f32);
                                t3215 = (t3154 * 3.0_f32);
                                t3216 = (t3152 * 3.0_f32);
                                t3217 = (t3150 * 3.0_f32);
                                t3218 = (t3212 + t3215);
                                t3219 = (t3213 + t3216);
                                t3220 = (t3214 + t3217);
                                t3221 = (t3154 * 0.800000011920929_f32);
                                t3222 = (t3152 * 0.800000011920929_f32);
                                t3223 = (t3150 * 0.800000011920929_f32);
                                t3224 = (axis[0] * 16.0_f32);
                                t3225 = (axis[1] * 16.0_f32);
                                t3226 = (axis[2] * 16.0_f32);
                                t3227 = (t3143 * 6.0_f32);
                                t3228 = (t3144 * 6.0_f32);
                                t3229 = (t3145 * 6.0_f32);
                                t3230 = (origin[0] - t3227);
                                t3231 = (origin[1] - t3228);
                                t3232 = (origin[2] - t3229);
                                t3233 = (t3230 - t3224);
                                t3234 = (t3231 - t3225);
                                t3235 = (t3232 - t3226);
                                t3236 = (t3221 + t3233);
                                t3237 = (t3222 + t3234);
                                t3238 = (t3223 + t3235);
                                geometry_contact(
                                    v,
                                    w,
                                    "line",
                                    [t3236, t3237, t3238],
                                    Some([t3218, t3219, t3220]),
                                    Response {
                                        thickness: 0.4000000059604645_f32,
                                        friction: 1.0_f32,
                                        bounce: 1.5_f32,
                                        correction: 1.0_f32,
                                    },
                                    0,
                                );
                                t3239 = (axis[0] * 8.0_f32);
                                t3240 = (axis[1] * 8.0_f32);
                                t3241 = (axis[2] * 8.0_f32);
                                t3242 = (t3154 * 3.0_f32);
                                t3243 = (t3152 * 3.0_f32);
                                t3244 = (t3150 * 3.0_f32);
                                t3245 = (t3239 + t3242);
                                t3246 = (t3240 + t3243);
                                t3247 = (t3241 + t3244);
                                t3248 = (t3154 * 0.800000011920929_f32);
                                t3249 = (t3152 * 0.800000011920929_f32);
                                t3250 = (t3150 * 0.800000011920929_f32);
                                t3251 = (axis[0] * 16.0_f32);
                                t3252 = (axis[1] * 16.0_f32);
                                t3253 = (axis[2] * 16.0_f32);
                                t3254 = (t3143 * 6.0_f32);
                                t3255 = (t3144 * 6.0_f32);
                                t3256 = (t3145 * 6.0_f32);
                                t3257 = (t3254 + origin[0]);
                                t3258 = (t3255 + origin[1]);
                                t3259 = (t3256 + origin[2]);
                                t3260 = (t3257 - t3251);
                                t3261 = (t3258 - t3252);
                                t3262 = (t3259 - t3253);
                                t3263 = (t3248 + t3260);
                                t3264 = (t3249 + t3261);
                                t3265 = (t3250 + t3262);
                                geometry_contact(
                                    v,
                                    w,
                                    "line",
                                    [t3263, t3264, t3265],
                                    Some([t3245, t3246, t3247]),
                                    Response {
                                        thickness: 0.4000000059604645_f32,
                                        friction: 1.0_f32,
                                        bounce: 1.5_f32,
                                        correction: 1.0_f32,
                                    },
                                    0,
                                );
                                t3266 = (t3169 + 16.0_f32);
                                t3267 = (t3266 * 0.3125_f32);
                                t3268 = (t3164 - t3267);
                                t3269 = !(0.800000011920929_f32 > t3268);
                                if t3269 {
                                } else {
                                    t3270 = (t3143 * 6.0_f32);
                                    t3271 = (t3144 * 6.0_f32);
                                    t3272 = (t3145 * 6.0_f32);
                                    t3273 = (t3270 + origin[0]);
                                    t3274 = (t3271 + origin[1]);
                                    t3275 = (t3272 + origin[2]);
                                    geometry_contact(
                                        v,
                                        w,
                                        "plane",
                                        [t3273, t3274, t3275],
                                        Some([t3143, t3144, t3145]),
                                        Response {
                                            thickness: 0.4000000059604645_f32,
                                            friction: 1.0_f32,
                                            bounce: 1.5_f32,
                                            correction: 1.0_f32,
                                        },
                                        0,
                                    );
                                    t3276 = (t3143 * 6.0_f32);
                                    t3277 = (t3144 * 6.0_f32);
                                    t3278 = (t3145 * 6.0_f32);
                                    t3279 = (origin[0] - t3276);
                                    t3280 = (origin[1] - t3277);
                                    t3281 = (origin[2] - t3278);
                                    geometry_contact(
                                        v,
                                        w,
                                        "plane",
                                        [t3279, t3280, t3281],
                                        Some([t3143, t3144, t3145]),
                                        Response {
                                            thickness: 0.4000000059604645_f32,
                                            friction: 1.0_f32,
                                            bounce: 1.5_f32,
                                            correction: 1.0_f32,
                                        },
                                        0,
                                    );
                                }
                            }
                        } else {
                            t3294 = !(6.0_f32 > t3160);
                            if t3294 {
                            } else {
                                t3295 = !(t3160 > -6.0_f32);
                                if t3295 {
                                } else {
                                    t3296 = (t3154 * 0.25_f32);
                                    t3297 = (t3152 * 0.25_f32);
                                    t3298 = (t3150 * 0.25_f32);
                                    t3299 = (origin[0] - t3296);
                                    t3300 = (origin[1] - t3297);
                                    t3301 = (origin[2] - t3298);
                                    t3302 = v.param(104);
                                    geometry_contact(
                                        v,
                                        w,
                                        "plane",
                                        [t3299, t3300, t3301],
                                        Some([t3154, t3152, t3150]),
                                        Response {
                                            thickness: 0.25_f32,
                                            friction: t3302,
                                            bounce: 0.30000001192092896_f32,
                                            correction: 0.029999999329447746_f32,
                                        },
                                        2,
                                    );
                                }
                            }
                            t3303 = !(0.800000011920929_f32 > t3164);
                            if t3303 {
                            } else {
                                t3304 = (t3143 * 6.0_f32);
                                t3305 = (t3144 * 6.0_f32);
                                t3306 = (t3145 * 6.0_f32);
                                t3307 = (t3304 + origin[0]);
                                t3308 = (t3305 + origin[1]);
                                t3309 = (t3306 + origin[2]);
                                geometry_contact(
                                    v,
                                    w,
                                    "plane",
                                    [t3307, t3308, t3309],
                                    Some([t3143, t3144, t3145]),
                                    Response {
                                        thickness: 0.4000000059604645_f32,
                                        friction: 1.0_f32,
                                        bounce: 1.5_f32,
                                        correction: 1.0_f32,
                                    },
                                    0,
                                );
                                t3310 = (t3143 * 6.0_f32);
                                t3311 = (t3144 * 6.0_f32);
                                t3312 = (t3145 * 6.0_f32);
                                t3313 = (origin[0] - t3310);
                                t3314 = (origin[1] - t3311);
                                t3315 = (origin[2] - t3312);
                                geometry_contact(
                                    v,
                                    w,
                                    "plane",
                                    [t3313, t3314, t3315],
                                    Some([t3143, t3144, t3145]),
                                    Response {
                                        thickness: 0.4000000059604645_f32,
                                        friction: 1.0_f32,
                                        bounce: 1.5_f32,
                                        correction: 1.0_f32,
                                    },
                                    0,
                                );
                            }
                            t3316 = (t3154 * 0.800000011920929_f32);
                            t3317 = (t3152 * 0.800000011920929_f32);
                            t3318 = (t3150 * 0.800000011920929_f32);
                            t3319 = (t3143 * 6.0_f32);
                            t3320 = (t3144 * 6.0_f32);
                            t3321 = (t3145 * 6.0_f32);
                            t3322 = (origin[0] - t3319);
                            t3323 = (origin[1] - t3320);
                            t3324 = (origin[2] - t3321);
                            t3325 = (t3316 + t3322);
                            t3326 = (t3317 + t3323);
                            t3327 = (t3318 + t3324);
                            geometry_contact(
                                v,
                                w,
                                "line",
                                [t3325, t3326, t3327],
                                Some([axis[0], axis[1], axis[2]]),
                                Response {
                                    thickness: 0.4000000059604645_f32,
                                    friction: 1.0_f32,
                                    bounce: 1.5_f32,
                                    correction: 1.0_f32,
                                },
                                0,
                            );
                            t3328 = (t3154 * 0.800000011920929_f32);
                            t3329 = (t3152 * 0.800000011920929_f32);
                            t3330 = (t3150 * 0.800000011920929_f32);
                            t3331 = (t3143 * 6.0_f32);
                            t3332 = (t3144 * 6.0_f32);
                            t3333 = (t3145 * 6.0_f32);
                            t3334 = (t3331 + origin[0]);
                            t3335 = (t3332 + origin[1]);
                            t3336 = (t3333 + origin[2]);
                            t3337 = (t3328 + t3334);
                            t3338 = (t3329 + t3335);
                            t3339 = (t3330 + t3336);
                            geometry_contact(
                                v,
                                w,
                                "line",
                                [t3337, t3338, t3339],
                                Some([axis[0], axis[1], axis[2]]),
                                Response {
                                    thickness: 0.4000000059604645_f32,
                                    friction: 1.0_f32,
                                    bounce: 1.5_f32,
                                    correction: 1.0_f32,
                                },
                                0,
                            );
                        }
                    } else {
                        t3346 = !(6.0_f32 > t3160);
                        if t3346 {
                        } else {
                            t3347 = !(t3160 > -6.0_f32);
                            if t3347 {
                            } else {
                                t3348 = (t3154 * 0.25_f32);
                                t3349 = (t3152 * 0.25_f32);
                                t3350 = (t3150 * 0.25_f32);
                                t3351 = (origin[0] - t3348);
                                t3352 = (origin[1] - t3349);
                                t3353 = (origin[2] - t3350);
                                t3354 = v.param(104);
                                geometry_contact(
                                    v,
                                    w,
                                    "plane",
                                    [t3351, t3352, t3353],
                                    Some([t3154, t3152, t3150]),
                                    Response {
                                        thickness: 0.25_f32,
                                        friction: t3354,
                                        bounce: 0.30000001192092896_f32,
                                        correction: 0.029999999329447746_f32,
                                    },
                                    2,
                                );
                            }
                        }
                        t3355 = !(0.800000011920929_f32 > t3164);
                        if t3355 {
                            t3356 = !(-0.5_f32 > t3164);
                            if t3356 {
                            } else {
                                t3357 = !(t3160 > -6.0_f32);
                                if t3357 {
                                } else {
                                    t3358 = !(6.0_f32 > t3160);
                                    if t3358 {
                                    } else {
                                        t3359 = (axis[0] * 8.0_f32);
                                        t3360 = (axis[1] * 8.0_f32);
                                        t3361 = (axis[2] * 8.0_f32);
                                        t3362 = (t3359 + origin[0]);
                                        t3363 = (t3360 + origin[1]);
                                        t3364 = (t3361 + origin[2]);
                                        geometry_contact(
                                            v,
                                            w,
                                            "plane",
                                            [t3362, t3363, t3364],
                                            Some([axis[0], axis[1], axis[2]]),
                                            Response {
                                                thickness: 0.4000000059604645_f32,
                                                friction: 1.0_f32,
                                                bounce: 1.5_f32,
                                                correction: 1.0_f32,
                                            },
                                            0,
                                        );
                                        t3365 = (axis[0] * 8.0_f32);
                                        t3366 = (axis[1] * 8.0_f32);
                                        t3367 = (axis[2] * 8.0_f32);
                                        t3368 = (origin[0] - t3365);
                                        t3369 = (origin[1] - t3366);
                                        t3370 = (origin[2] - t3367);
                                        geometry_contact(
                                            v,
                                            w,
                                            "plane",
                                            [t3368, t3369, t3370],
                                            Some([axis[0], axis[1], axis[2]]),
                                            Response {
                                                thickness: 0.4000000059604645_f32,
                                                friction: 1.0_f32,
                                                bounce: 1.5_f32,
                                                correction: 1.0_f32,
                                            },
                                            0,
                                        );
                                    }
                                }
                                t3371 = (axis[0] * 8.0_f32);
                                t3372 = (axis[1] * 8.0_f32);
                                t3373 = (axis[2] * 8.0_f32);
                                t3374 = (t3143 * 6.0_f32);
                                t3375 = (t3144 * 6.0_f32);
                                t3376 = (t3145 * 6.0_f32);
                                t3377 = (origin[0] - t3374);
                                t3378 = (origin[1] - t3375);
                                t3379 = (origin[2] - t3376);
                                t3380 = (t3371 + t3377);
                                t3381 = (t3372 + t3378);
                                t3382 = (t3373 + t3379);
                                geometry_contact(
                                    v,
                                    w,
                                    "line",
                                    [t3380, t3381, t3382],
                                    Some([t3154, t3152, t3150]),
                                    Response {
                                        thickness: 0.4000000059604645_f32,
                                        friction: 1.0_f32,
                                        bounce: 1.5_f32,
                                        correction: 1.0_f32,
                                    },
                                    0,
                                );
                                t3383 = (axis[0] * 8.0_f32);
                                t3384 = (axis[1] * 8.0_f32);
                                t3385 = (axis[2] * 8.0_f32);
                                t3386 = (t3143 * 6.0_f32);
                                t3387 = (t3144 * 6.0_f32);
                                t3388 = (t3145 * 6.0_f32);
                                t3389 = (t3386 + origin[0]);
                                t3390 = (t3387 + origin[1]);
                                t3391 = (t3388 + origin[2]);
                                t3392 = (t3383 + t3389);
                                t3393 = (t3384 + t3390);
                                t3394 = (t3385 + t3391);
                                geometry_contact(
                                    v,
                                    w,
                                    "line",
                                    [t3392, t3393, t3394],
                                    Some([t3154, t3152, t3150]),
                                    Response {
                                        thickness: 0.4000000059604645_f32,
                                        friction: 1.0_f32,
                                        bounce: 1.5_f32,
                                        correction: 1.0_f32,
                                    },
                                    0,
                                );
                                t3395 = (axis[0] * 8.0_f32);
                                t3396 = (axis[1] * 8.0_f32);
                                t3397 = (axis[2] * 8.0_f32);
                                t3398 = (t3143 * 6.0_f32);
                                t3399 = (t3144 * 6.0_f32);
                                t3400 = (t3145 * 6.0_f32);
                                t3401 = (origin[0] - t3398);
                                t3402 = (origin[1] - t3399);
                                t3403 = (origin[2] - t3400);
                                t3404 = (t3401 - t3395);
                                t3405 = (t3402 - t3396);
                                t3406 = (t3403 - t3397);
                                geometry_contact(
                                    v,
                                    w,
                                    "line",
                                    [t3404, t3405, t3406],
                                    Some([t3154, t3152, t3150]),
                                    Response {
                                        thickness: 0.4000000059604645_f32,
                                        friction: 1.0_f32,
                                        bounce: 1.5_f32,
                                        correction: 1.0_f32,
                                    },
                                    0,
                                );
                                t3407 = (axis[0] * 8.0_f32);
                                t3408 = (axis[1] * 8.0_f32);
                                t3409 = (axis[2] * 8.0_f32);
                                t3410 = (t3143 * 6.0_f32);
                                t3411 = (t3144 * 6.0_f32);
                                t3412 = (t3145 * 6.0_f32);
                                t3413 = (t3410 + origin[0]);
                                t3414 = (t3411 + origin[1]);
                                t3415 = (t3412 + origin[2]);
                                t3416 = (t3413 - t3407);
                                t3417 = (t3414 - t3408);
                                t3418 = (t3415 - t3409);
                                geometry_contact(
                                    v,
                                    w,
                                    "line",
                                    [t3416, t3417, t3418],
                                    Some([t3154, t3152, t3150]),
                                    Response {
                                        thickness: 0.4000000059604645_f32,
                                        friction: 1.0_f32,
                                        bounce: 1.5_f32,
                                        correction: 1.0_f32,
                                    },
                                    0,
                                );
                            }
                        } else {
                            t3419 = !(t3164 > -0.10000000149011612_f32);
                            if t3419 {
                                t3420 = !(-0.5_f32 > t3164);
                                if t3420 {
                                } else {
                                    t3421 = !(t3160 > -6.0_f32);
                                    if t3421 {
                                    } else {
                                        t3422 = !(6.0_f32 > t3160);
                                        if t3422 {
                                        } else {
                                            t3423 = (axis[0] * 8.0_f32);
                                            t3424 = (axis[1] * 8.0_f32);
                                            t3425 = (axis[2] * 8.0_f32);
                                            t3426 = (t3423 + origin[0]);
                                            t3427 = (t3424 + origin[1]);
                                            t3428 = (t3425 + origin[2]);
                                            geometry_contact(
                                                v,
                                                w,
                                                "plane",
                                                [t3426, t3427, t3428],
                                                Some([axis[0], axis[1], axis[2]]),
                                                Response {
                                                    thickness: 0.4000000059604645_f32,
                                                    friction: 1.0_f32,
                                                    bounce: 1.5_f32,
                                                    correction: 1.0_f32,
                                                },
                                                0,
                                            );
                                            t3429 = (axis[0] * 8.0_f32);
                                            t3430 = (axis[1] * 8.0_f32);
                                            t3431 = (axis[2] * 8.0_f32);
                                            t3432 = (origin[0] - t3429);
                                            t3433 = (origin[1] - t3430);
                                            t3434 = (origin[2] - t3431);
                                            geometry_contact(
                                                v,
                                                w,
                                                "plane",
                                                [t3432, t3433, t3434],
                                                Some([axis[0], axis[1], axis[2]]),
                                                Response {
                                                    thickness: 0.4000000059604645_f32,
                                                    friction: 1.0_f32,
                                                    bounce: 1.5_f32,
                                                    correction: 1.0_f32,
                                                },
                                                0,
                                            );
                                        }
                                    }
                                    t3435 = (axis[0] * 8.0_f32);
                                    t3436 = (axis[1] * 8.0_f32);
                                    t3437 = (axis[2] * 8.0_f32);
                                    t3438 = (t3143 * 6.0_f32);
                                    t3439 = (t3144 * 6.0_f32);
                                    t3440 = (t3145 * 6.0_f32);
                                    t3441 = (origin[0] - t3438);
                                    t3442 = (origin[1] - t3439);
                                    t3443 = (origin[2] - t3440);
                                    t3444 = (t3435 + t3441);
                                    t3445 = (t3436 + t3442);
                                    t3446 = (t3437 + t3443);
                                    geometry_contact(
                                        v,
                                        w,
                                        "line",
                                        [t3444, t3445, t3446],
                                        Some([t3154, t3152, t3150]),
                                        Response {
                                            thickness: 0.4000000059604645_f32,
                                            friction: 1.0_f32,
                                            bounce: 1.5_f32,
                                            correction: 1.0_f32,
                                        },
                                        0,
                                    );
                                    t3447 = (axis[0] * 8.0_f32);
                                    t3448 = (axis[1] * 8.0_f32);
                                    t3449 = (axis[2] * 8.0_f32);
                                    t3450 = (t3143 * 6.0_f32);
                                    t3451 = (t3144 * 6.0_f32);
                                    t3452 = (t3145 * 6.0_f32);
                                    t3453 = (t3450 + origin[0]);
                                    t3454 = (t3451 + origin[1]);
                                    t3455 = (t3452 + origin[2]);
                                    t3456 = (t3447 + t3453);
                                    t3457 = (t3448 + t3454);
                                    t3458 = (t3449 + t3455);
                                    geometry_contact(
                                        v,
                                        w,
                                        "line",
                                        [t3456, t3457, t3458],
                                        Some([t3154, t3152, t3150]),
                                        Response {
                                            thickness: 0.4000000059604645_f32,
                                            friction: 1.0_f32,
                                            bounce: 1.5_f32,
                                            correction: 1.0_f32,
                                        },
                                        0,
                                    );
                                    t3459 = (axis[0] * 8.0_f32);
                                    t3460 = (axis[1] * 8.0_f32);
                                    t3461 = (axis[2] * 8.0_f32);
                                    t3462 = (t3143 * 6.0_f32);
                                    t3463 = (t3144 * 6.0_f32);
                                    t3464 = (t3145 * 6.0_f32);
                                    t3465 = (origin[0] - t3462);
                                    t3466 = (origin[1] - t3463);
                                    t3467 = (origin[2] - t3464);
                                    t3468 = (t3465 - t3459);
                                    t3469 = (t3466 - t3460);
                                    t3470 = (t3467 - t3461);
                                    geometry_contact(
                                        v,
                                        w,
                                        "line",
                                        [t3468, t3469, t3470],
                                        Some([t3154, t3152, t3150]),
                                        Response {
                                            thickness: 0.4000000059604645_f32,
                                            friction: 1.0_f32,
                                            bounce: 1.5_f32,
                                            correction: 1.0_f32,
                                        },
                                        0,
                                    );
                                    t3471 = (axis[0] * 8.0_f32);
                                    t3472 = (axis[1] * 8.0_f32);
                                    t3473 = (axis[2] * 8.0_f32);
                                    t3474 = (t3143 * 6.0_f32);
                                    t3475 = (t3144 * 6.0_f32);
                                    t3476 = (t3145 * 6.0_f32);
                                    t3477 = (t3474 + origin[0]);
                                    t3478 = (t3475 + origin[1]);
                                    t3479 = (t3476 + origin[2]);
                                    t3480 = (t3477 - t3471);
                                    t3481 = (t3478 - t3472);
                                    t3482 = (t3479 - t3473);
                                    geometry_contact(
                                        v,
                                        w,
                                        "line",
                                        [t3480, t3481, t3482],
                                        Some([t3154, t3152, t3150]),
                                        Response {
                                            thickness: 0.4000000059604645_f32,
                                            friction: 1.0_f32,
                                            bounce: 1.5_f32,
                                            correction: 1.0_f32,
                                        },
                                        0,
                                    );
                                }
                            } else {
                                t3483 = (t3143 * 6.0_f32);
                                t3484 = (t3144 * 6.0_f32);
                                t3485 = (t3145 * 6.0_f32);
                                t3486 = (t3483 + origin[0]);
                                t3487 = (t3484 + origin[1]);
                                t3488 = (t3485 + origin[2]);
                                geometry_contact(
                                    v,
                                    w,
                                    "plane",
                                    [t3486, t3487, t3488],
                                    Some([t3143, t3144, t3145]),
                                    Response {
                                        thickness: 0.4000000059604645_f32,
                                        friction: 1.0_f32,
                                        bounce: 1.5_f32,
                                        correction: 1.0_f32,
                                    },
                                    0,
                                );
                                t3489 = (t3143 * 6.0_f32);
                                t3490 = (t3144 * 6.0_f32);
                                t3491 = (t3145 * 6.0_f32);
                                t3492 = (origin[0] - t3489);
                                t3493 = (origin[1] - t3490);
                                t3494 = (origin[2] - t3491);
                                geometry_contact(
                                    v,
                                    w,
                                    "plane",
                                    [t3492, t3493, t3494],
                                    Some([t3143, t3144, t3145]),
                                    Response {
                                        thickness: 0.4000000059604645_f32,
                                        friction: 1.0_f32,
                                        bounce: 1.5_f32,
                                        correction: 1.0_f32,
                                    },
                                    0,
                                );
                            }
                        }
                        t3495 = (t3154 * 0.800000011920929_f32);
                        t3496 = (t3152 * 0.800000011920929_f32);
                        t3497 = (t3150 * 0.800000011920929_f32);
                        t3498 = (t3143 * 6.0_f32);
                        t3499 = (t3144 * 6.0_f32);
                        t3500 = (t3145 * 6.0_f32);
                        t3501 = (origin[0] - t3498);
                        t3502 = (origin[1] - t3499);
                        t3503 = (origin[2] - t3500);
                        t3504 = (t3495 + t3501);
                        t3505 = (t3496 + t3502);
                        t3506 = (t3497 + t3503);
                        geometry_contact(
                            v,
                            w,
                            "line",
                            [t3504, t3505, t3506],
                            Some([axis[0], axis[1], axis[2]]),
                            Response {
                                thickness: 0.4000000059604645_f32,
                                friction: 1.0_f32,
                                bounce: 1.5_f32,
                                correction: 1.0_f32,
                            },
                            0,
                        );
                        t3507 = (t3154 * 0.800000011920929_f32);
                        t3508 = (t3152 * 0.800000011920929_f32);
                        t3509 = (t3150 * 0.800000011920929_f32);
                        t3510 = (t3143 * 6.0_f32);
                        t3511 = (t3144 * 6.0_f32);
                        t3512 = (t3145 * 6.0_f32);
                        t3513 = (t3510 + origin[0]);
                        t3514 = (t3511 + origin[1]);
                        t3515 = (t3512 + origin[2]);
                        t3516 = (t3507 + t3513);
                        t3517 = (t3508 + t3514);
                        t3518 = (t3509 + t3515);
                        geometry_contact(
                            v,
                            w,
                            "line",
                            [t3516, t3517, t3518],
                            Some([axis[0], axis[1], axis[2]]),
                            Response {
                                thickness: 0.4000000059604645_f32,
                                friction: 1.0_f32,
                                bounce: 1.5_f32,
                                correction: 1.0_f32,
                            },
                            0,
                        );
                        t3519 = (t3154 * 0.10000000149011612_f32);
                        t3520 = (t3152 * 0.10000000149011612_f32);
                        t3521 = (t3150 * 0.10000000149011612_f32);
                        t3522 = (t3143 * 6.0_f32);
                        t3523 = (t3144 * 6.0_f32);
                        t3524 = (t3145 * 6.0_f32);
                        t3525 = (origin[0] - t3522);
                        t3526 = (origin[1] - t3523);
                        t3527 = (origin[2] - t3524);
                        t3528 = (t3525 - t3519);
                        t3529 = (t3526 - t3520);
                        t3530 = (t3527 - t3521);
                        geometry_contact(
                            v,
                            w,
                            "line",
                            [t3528, t3529, t3530],
                            Some([axis[0], axis[1], axis[2]]),
                            Response {
                                thickness: 0.4000000059604645_f32,
                                friction: 1.0_f32,
                                bounce: 1.5_f32,
                                correction: 1.0_f32,
                            },
                            0,
                        );
                        t3531 = (t3154 * 0.10000000149011612_f32);
                        t3532 = (t3152 * 0.10000000149011612_f32);
                        t3533 = (t3150 * 0.10000000149011612_f32);
                        t3534 = (t3143 * 6.0_f32);
                        t3535 = (t3144 * 6.0_f32);
                        t3536 = (t3145 * 6.0_f32);
                        t3537 = (t3534 + origin[0]);
                        t3538 = (t3535 + origin[1]);
                        t3539 = (t3536 + origin[2]);
                        t3540 = (t3537 - t3531);
                        t3541 = (t3538 - t3532);
                        t3542 = (t3539 - t3533);
                        geometry_contact(
                            v,
                            w,
                            "line",
                            [t3540, t3541, t3542],
                            Some([axis[0], axis[1], axis[2]]),
                            Response {
                                thickness: 0.4000000059604645_f32,
                                friction: 1.0_f32,
                                bounce: 1.5_f32,
                                correction: 1.0_f32,
                            },
                            0,
                        );
                    }
                } else {
                    t3549 = !(6.0_f32 > t3160);
                    if t3549 {
                    } else {
                        t3550 = !(t3160 > -6.0_f32);
                        if t3550 {
                        } else {
                            t3551 = (t3154 * 0.25_f32);
                            t3552 = (t3152 * 0.25_f32);
                            t3553 = (t3150 * 0.25_f32);
                            t3554 = (origin[0] - t3551);
                            t3555 = (origin[1] - t3552);
                            t3556 = (origin[2] - t3553);
                            t3557 = v.param(104);
                            geometry_contact(
                                v,
                                w,
                                "plane",
                                [t3554, t3555, t3556],
                                Some([t3154, t3152, t3150]),
                                Response {
                                    thickness: 0.25_f32,
                                    friction: t3557,
                                    bounce: 0.30000001192092896_f32,
                                    correction: 0.029999999329447746_f32,
                                },
                                2,
                            );
                        }
                    }
                    t3558 = !(0.800000011920929_f32 > t3164);
                    if t3558 {
                    } else {
                        t3559 = (t3143 * 6.0_f32);
                        t3560 = (t3144 * 6.0_f32);
                        t3561 = (t3145 * 6.0_f32);
                        t3562 = (t3559 + origin[0]);
                        t3563 = (t3560 + origin[1]);
                        t3564 = (t3561 + origin[2]);
                        geometry_contact(
                            v,
                            w,
                            "plane",
                            [t3562, t3563, t3564],
                            Some([t3143, t3144, t3145]),
                            Response {
                                thickness: 0.4000000059604645_f32,
                                friction: 1.0_f32,
                                bounce: 1.5_f32,
                                correction: 1.0_f32,
                            },
                            0,
                        );
                        t3565 = (t3143 * 6.0_f32);
                        t3566 = (t3144 * 6.0_f32);
                        t3567 = (t3145 * 6.0_f32);
                        t3568 = (origin[0] - t3565);
                        t3569 = (origin[1] - t3566);
                        t3570 = (origin[2] - t3567);
                        geometry_contact(
                            v,
                            w,
                            "plane",
                            [t3568, t3569, t3570],
                            Some([t3143, t3144, t3145]),
                            Response {
                                thickness: 0.4000000059604645_f32,
                                friction: 1.0_f32,
                                bounce: 1.5_f32,
                                correction: 1.0_f32,
                            },
                            0,
                        );
                    }
                    t3571 = (t3154 * 0.800000011920929_f32);
                    t3572 = (t3152 * 0.800000011920929_f32);
                    t3573 = (t3150 * 0.800000011920929_f32);
                    t3574 = (t3143 * 6.0_f32);
                    t3575 = (t3144 * 6.0_f32);
                    t3576 = (t3145 * 6.0_f32);
                    t3577 = (origin[0] - t3574);
                    t3578 = (origin[1] - t3575);
                    t3579 = (origin[2] - t3576);
                    t3580 = (t3571 + t3577);
                    t3581 = (t3572 + t3578);
                    t3582 = (t3573 + t3579);
                    geometry_contact(
                        v,
                        w,
                        "line",
                        [t3580, t3581, t3582],
                        Some([axis[0], axis[1], axis[2]]),
                        Response {
                            thickness: 0.4000000059604645_f32,
                            friction: 1.0_f32,
                            bounce: 1.5_f32,
                            correction: 1.0_f32,
                        },
                        0,
                    );
                    t3583 = (t3154 * 0.800000011920929_f32);
                    t3584 = (t3152 * 0.800000011920929_f32);
                    t3585 = (t3150 * 0.800000011920929_f32);
                    t3586 = (t3143 * 6.0_f32);
                    t3587 = (t3144 * 6.0_f32);
                    t3588 = (t3145 * 6.0_f32);
                    t3589 = (t3586 + origin[0]);
                    t3590 = (t3587 + origin[1]);
                    t3591 = (t3588 + origin[2]);
                    t3592 = (t3583 + t3589);
                    t3593 = (t3584 + t3590);
                    t3594 = (t3585 + t3591);
                    geometry_contact(
                        v,
                        w,
                        "line",
                        [t3592, t3593, t3594],
                        Some([axis[0], axis[1], axis[2]]),
                        Response {
                            thickness: 0.4000000059604645_f32,
                            friction: 1.0_f32,
                            bounce: 1.5_f32,
                            correction: 1.0_f32,
                        },
                        0,
                    );
                }
            } else {
                t3601 = (axis[0] * 8.0_f32);
                t3602 = (axis[1] * 8.0_f32);
                t3603 = (axis[2] * 8.0_f32);
                t3604 = (t3154 * 3.0_f32);
                t3605 = (t3152 * 3.0_f32);
                t3606 = (t3150 * 3.0_f32);
                t3607 = (t3604 - t3601);
                t3608 = (t3605 - t3602);
                t3609 = (t3606 - t3603);
                t3610 = (t3154 * 0.800000011920929_f32);
                t3611 = (t3152 * 0.800000011920929_f32);
                t3612 = (t3150 * 0.800000011920929_f32);
                t3613 = (axis[0] * 16.0_f32);
                t3614 = (axis[1] * 16.0_f32);
                t3615 = (axis[2] * 16.0_f32);
                t3616 = (t3143 * 6.0_f32);
                t3617 = (t3144 * 6.0_f32);
                t3618 = (t3145 * 6.0_f32);
                t3619 = (origin[0] - t3616);
                t3620 = (origin[1] - t3617);
                t3621 = (origin[2] - t3618);
                t3622 = (t3613 + t3619);
                t3623 = (t3614 + t3620);
                t3624 = (t3615 + t3621);
                t3625 = (t3610 + t3622);
                t3626 = (t3611 + t3623);
                t3627 = (t3612 + t3624);
                geometry_contact(
                    v,
                    w,
                    "line",
                    [t3625, t3626, t3627],
                    Some([t3607, t3608, t3609]),
                    Response {
                        thickness: 0.4000000059604645_f32,
                        friction: 1.0_f32,
                        bounce: 1.5_f32,
                        correction: 1.0_f32,
                    },
                    0,
                );
                t3628 = (axis[0] * 8.0_f32);
                t3629 = (axis[1] * 8.0_f32);
                t3630 = (axis[2] * 8.0_f32);
                t3631 = (t3154 * 3.0_f32);
                t3632 = (t3152 * 3.0_f32);
                t3633 = (t3150 * 3.0_f32);
                t3634 = (t3631 - t3628);
                t3635 = (t3632 - t3629);
                t3636 = (t3633 - t3630);
                t3637 = (t3154 * 0.800000011920929_f32);
                t3638 = (t3152 * 0.800000011920929_f32);
                t3639 = (t3150 * 0.800000011920929_f32);
                t3640 = (axis[0] * 16.0_f32);
                t3641 = (axis[1] * 16.0_f32);
                t3642 = (axis[2] * 16.0_f32);
                t3643 = (t3143 * 6.0_f32);
                t3644 = (t3144 * 6.0_f32);
                t3645 = (t3145 * 6.0_f32);
                t3646 = (t3643 + origin[0]);
                t3647 = (t3644 + origin[1]);
                t3648 = (t3645 + origin[2]);
                t3649 = (t3640 + t3646);
                t3650 = (t3641 + t3647);
                t3651 = (t3642 + t3648);
                t3652 = (t3637 + t3649);
                t3653 = (t3638 + t3650);
                t3654 = (t3639 + t3651);
                geometry_contact(
                    v,
                    w,
                    "line",
                    [t3652, t3653, t3654],
                    Some([t3634, t3635, t3636]),
                    Response {
                        thickness: 0.4000000059604645_f32,
                        friction: 1.0_f32,
                        bounce: 1.5_f32,
                        correction: 1.0_f32,
                    },
                    0,
                );
                t3655 = (t3169 - 16.0_f32);
                t3656 = (t3655 * 0.3125_f32);
                t3657 = (t3656 + t3164);
                t3658 = !(0.800000011920929_f32 > t3657);
                if t3658 {
                } else {
                    t3659 = (t3143 * 6.0_f32);
                    t3660 = (t3144 * 6.0_f32);
                    t3661 = (t3145 * 6.0_f32);
                    t3662 = (t3659 + origin[0]);
                    t3663 = (t3660 + origin[1]);
                    t3664 = (t3661 + origin[2]);
                    geometry_contact(
                        v,
                        w,
                        "plane",
                        [t3662, t3663, t3664],
                        Some([t3143, t3144, t3145]),
                        Response {
                            thickness: 0.4000000059604645_f32,
                            friction: 1.0_f32,
                            bounce: 1.5_f32,
                            correction: 1.0_f32,
                        },
                        0,
                    );
                    t3665 = (t3143 * 6.0_f32);
                    t3666 = (t3144 * 6.0_f32);
                    t3667 = (t3145 * 6.0_f32);
                    t3668 = (origin[0] - t3665);
                    t3669 = (origin[1] - t3666);
                    t3670 = (origin[2] - t3667);
                    geometry_contact(
                        v,
                        w,
                        "plane",
                        [t3668, t3669, t3670],
                        Some([t3143, t3144, t3145]),
                        Response {
                            thickness: 0.4000000059604645_f32,
                            friction: 1.0_f32,
                            bounce: 1.5_f32,
                            correction: 1.0_f32,
                        },
                        0,
                    );
                }
            }
        } else {
            t3683 = (t3154 * 0.44999998807907104_f32);
            t3684 = (t3152 * 0.44999998807907104_f32);
            t3685 = (t3150 * 0.44999998807907104_f32);
            t3686 = (axis[0] * 20.0_f32);
            t3687 = (axis[1] * 20.0_f32);
            t3688 = (axis[2] * 20.0_f32);
            t3689 = (t3143 * 6.0_f32);
            t3690 = (t3144 * 6.0_f32);
            t3691 = (t3145 * 6.0_f32);
            t3692 = (origin[0] - t3689);
            t3693 = (origin[1] - t3690);
            t3694 = (origin[2] - t3691);
            t3695 = (t3686 + t3692);
            t3696 = (t3687 + t3693);
            t3697 = (t3688 + t3694);
            t3698 = (t3695 - t3683);
            t3699 = (t3696 - t3684);
            t3700 = (t3697 - t3685);
            geometry_contact(
                v,
                w,
                "point",
                [t3698, t3699, t3700],
                None,
                Response {
                    thickness: 0.4000000059604645_f32,
                    friction: 1.0_f32,
                    bounce: 1.5_f32,
                    correction: 1.0_f32,
                },
                0,
            );
            t3701 = (t3154 * 0.44999998807907104_f32);
            t3702 = (t3152 * 0.44999998807907104_f32);
            t3703 = (t3150 * 0.44999998807907104_f32);
            t3704 = (axis[0] * 20.0_f32);
            t3705 = (axis[1] * 20.0_f32);
            t3706 = (axis[2] * 20.0_f32);
            t3707 = (t3143 * 6.0_f32);
            t3708 = (t3144 * 6.0_f32);
            t3709 = (t3145 * 6.0_f32);
            t3710 = (t3707 + origin[0]);
            t3711 = (t3708 + origin[1]);
            t3712 = (t3709 + origin[2]);
            t3713 = (t3704 + t3710);
            t3714 = (t3705 + t3711);
            t3715 = (t3706 + t3712);
            t3716 = (t3713 - t3701);
            t3717 = (t3714 - t3702);
            t3718 = (t3715 - t3703);
            geometry_contact(
                v,
                w,
                "point",
                [t3716, t3717, t3718],
                None,
                Response {
                    thickness: 0.4000000059604645_f32,
                    friction: 1.0_f32,
                    bounce: 1.5_f32,
                    correction: 1.0_f32,
                },
                0,
            );
        }
    }
    return;
}
fn kind_19(v: &mut Vehicle, w: &mut World, origin: V3, axis: V3, scratch: &mut V3) {
    let mut t3725: f32 = 0.0;
    let mut t3726: f32 = 0.0;
    let mut t3727: f32 = 0.0;
    let mut t3731: f32 = 0.0;
    let mut t3732: f32 = 0.0;
    let mut t3733: f32 = 0.0;
    let mut t3734: f32 = 0.0;
    let mut t3735: f32 = 0.0;
    let mut t3736: f32 = 0.0;
    let mut t3737: bool = false;
    let mut t3738: f32 = 0.0;
    let mut t3739: f32 = 0.0;
    let mut t3740: f32 = 0.0;
    let mut t3741: f32 = 0.0;
    let mut t3742: bool = false;
    let mut t3743: f32 = 0.0;
    let mut t3744: f32 = 0.0;
    let mut t3745: f32 = 0.0;
    let mut t3746: f32 = 0.0;
    let mut t3747: f32 = 0.0;
    let mut t3748: f32 = 0.0;
    let mut t3749: f32 = 0.0;
    let mut t3750: f32 = 0.0;
    let mut t3751: f32 = 0.0;
    let mut t3752: f32 = 0.0;
    let mut t3753: f32 = 0.0;
    let mut t3754: f32 = 0.0;
    t3725 = (v.state.vec(0x58)[0] - origin[0]);
    t3726 = (v.state.vec(0x58)[1] - origin[1]);
    t3727 = (v.state.vec(0x58)[2] - origin[2]);
    t3731 = (t3725 * t3725);
    t3732 = (t3727 * t3727);
    t3733 = (t3731 + t3732);
    t3734 = v.param(24);
    t3735 = (t3734 + 5.0_f32);
    t3736 = (t3735 * t3735);
    t3737 = !(t3736 > t3733);
    if t3737 {
    } else {
        t3738 = (t3725 * 0.0_f32);
        t3739 = (t3727 * 0.0_f32);
        t3740 = (t3738 + t3726);
        t3741 = (t3740 + t3739);
        t3742 = !(17.0_f32 > t3741);
        if t3742 {
        } else {
            geometry_contact(
                v,
                w,
                "line",
                [origin[0], origin[1], origin[2]],
                Some([0.0_f32, 1.0_f32, 0.0_f32]),
                Response {
                    thickness: 0.30000001192092896_f32,
                    friction: 1.5_f32,
                    bounce: 1.0_f32,
                    correction: 1.0_f32,
                },
                0,
            );
        }
        t3743 = (0.0_f32 * 15.0_f32);
        t3744 = (1.0_f32 * 15.0_f32);
        t3745 = (0.0_f32 * 15.0_f32);
        t3746 = (t3743 + origin[0]);
        t3747 = (t3744 + origin[1]);
        t3748 = (t3745 + origin[2]);
        geometry_contact(
            v,
            w,
            "point",
            [t3746, t3747, t3748],
            None,
            Response {
                thickness: 4.0_f32,
                friction: 1.0_f32,
                bounce: 0.20000000298023224_f32,
                correction: 0.0_f32,
            },
            0,
        );
        t3749 = (0.0_f32 * 6.0_f32);
        t3750 = (1.0_f32 * 6.0_f32);
        t3751 = (0.0_f32 * 6.0_f32);
        t3752 = (t3749 + origin[0]);
        t3753 = (t3750 + origin[1]);
        t3754 = (t3751 + origin[2]);
        geometry_contact(
            v,
            w,
            "point",
            [t3752, t3753, t3754],
            None,
            Response {
                thickness: 5.0_f32,
                friction: 1.0_f32,
                bounce: 0.20000000298023224_f32,
                correction: 0.0_f32,
            },
            0,
        );
    }
    return;
}
fn kind_20(v: &mut Vehicle, w: &mut World, origin: V3, axis: V3, scratch: &mut V3) {
    let mut t3755: f32 = 0.0;
    let mut t3756: f32 = 0.0;
    let mut t3757: f32 = 0.0;
    let mut t3761: f32 = 0.0;
    let mut t3762: f32 = 0.0;
    let mut t3763: f32 = 0.0;
    let mut t3764: f32 = 0.0;
    let mut t3765: f32 = 0.0;
    let mut t3766: f32 = 0.0;
    let mut t3767: bool = false;
    let mut t3768: f32 = 0.0;
    let mut t3769: f32 = 0.0;
    let mut t3770: f32 = 0.0;
    let mut t3771: f32 = 0.0;
    let mut t3772: bool = false;
    let mut t3773: f32 = 0.0;
    let mut t3774: f32 = 0.0;
    let mut t3775: f32 = 0.0;
    let mut t3776: f32 = 0.0;
    let mut t3777: f32 = 0.0;
    let mut t3778: f32 = 0.0;
    t3755 = (v.state.vec(0x58)[0] - origin[0]);
    t3756 = (v.state.vec(0x58)[1] - origin[1]);
    t3757 = (v.state.vec(0x58)[2] - origin[2]);
    t3761 = (t3755 * t3755);
    t3762 = (t3757 * t3757);
    t3763 = (t3761 + t3762);
    t3764 = v.param(24);
    t3765 = (t3764 + 5.0_f32);
    t3766 = (t3765 * t3765);
    t3767 = !(t3766 > t3763);
    if t3767 {
    } else {
        t3768 = (t3755 * 0.0_f32);
        t3769 = (t3757 * 0.0_f32);
        t3770 = (t3768 + t3756);
        t3771 = (t3770 + t3769);
        t3772 = !(15.0_f32 > t3771);
        if t3772 {
        } else {
            geometry_contact(
                v,
                w,
                "line",
                [origin[0], origin[1], origin[2]],
                Some([0.0_f32, 1.0_f32, 0.0_f32]),
                Response {
                    thickness: 0.30000001192092896_f32,
                    friction: 1.5_f32,
                    bounce: 1.0_f32,
                    correction: 1.0_f32,
                },
                0,
            );
        }
        t3773 = (0.0_f32 * 12.0_f32);
        t3774 = (1.0_f32 * 12.0_f32);
        t3775 = (0.0_f32 * 12.0_f32);
        t3776 = (t3773 + origin[0]);
        t3777 = (t3774 + origin[1]);
        t3778 = (t3775 + origin[2]);
        geometry_contact(
            v,
            w,
            "point",
            [t3776, t3777, t3778],
            None,
            Response {
                thickness: 5.0_f32,
                friction: 1.0_f32,
                bounce: 0.20000000298023224_f32,
                correction: 0.0_f32,
            },
            0,
        );
    }
    return;
}
fn kind_21(v: &mut Vehicle, w: &mut World, origin: V3, axis: V3, scratch: &mut V3) {
    let mut t3779: f32 = 0.0;
    let mut t3780: f32 = 0.0;
    let mut t3781: f32 = 0.0;
    let mut t3782: f32 = 0.0;
    let mut t3783: f32 = 0.0;
    let mut t3784: f32 = 0.0;
    let mut t3785: f32 = 0.0;
    let mut t3786: f32 = 0.0;
    let mut t3787: f32 = 0.0;
    let mut t3788: f32 = 0.0;
    let mut t3789: f32 = 0.0;
    let mut t3790: f32 = 0.0;
    let mut t3791: bool = false;
    let mut t3792: f32 = 0.0;
    let mut t3793: f32 = 0.0;
    let mut t3794: f32 = 0.0;
    let mut t3795: f32 = 0.0;
    let mut t3796: bool = false;
    let mut t3797: bool = false;
    let mut t3811: bool = false;
    let mut t3825: f32 = 0.0;
    let mut t3826: f32 = 0.0;
    let mut t3827: f32 = 0.0;
    let mut t3828: f32 = 0.0;
    let mut t3829: f32 = 0.0;
    let mut t3830: f32 = 0.0;
    let mut t3831: f32 = 0.0;
    let mut t3832: f32 = 0.0;
    let mut t3833: f32 = 0.0;
    let mut t3834: f32 = 0.0;
    let mut t3835: f32 = 0.0;
    let mut t3836: f32 = 0.0;
    let mut t3837: f32 = 0.0;
    let mut t3838: f32 = 0.0;
    let mut t3839: f32 = 0.0;
    let mut t3840: f32 = 0.0;
    let mut t3841: f32 = 0.0;
    let mut t3842: f32 = 0.0;
    let mut t3843: f32 = 0.0;
    let mut t3844: f32 = 0.0;
    let mut t3845: f32 = 0.0;
    let mut t3846: f32 = 0.0;
    let mut t3847: f32 = 0.0;
    let mut t3848: f32 = 0.0;
    let mut t3798: bool = false;
    let mut t3812: bool = false;
    let mut t3799: f32 = 0.0;
    let mut t3800: f32 = 0.0;
    let mut t3801: f32 = 0.0;
    let mut t3802: f32 = 0.0;
    let mut t3803: f32 = 0.0;
    let mut t3804: f32 = 0.0;
    let mut t3813: f32 = 0.0;
    let mut t3814: f32 = 0.0;
    let mut t3815: f32 = 0.0;
    let mut t3816: f32 = 0.0;
    let mut t3817: f32 = 0.0;
    let mut t3818: f32 = 0.0;
    t3779 = (v.state.vec(0x58)[0] - origin[0]);
    t3780 = (v.state.vec(0x58)[1] - origin[1]);
    t3781 = (v.state.vec(0x58)[2] - origin[2]);
    t3782 = scratch[0];
    t3783 = scratch[1];
    t3784 = scratch[2];
    t3785 = (t3779 * t3779);
    t3786 = (t3781 * t3781);
    t3787 = (t3785 + t3786);
    t3788 = v.param(24);
    t3789 = (t3788 + 1.7000000476837158_f32);
    t3790 = (t3789 * t3789);
    t3791 = !(t3790 > t3787);
    if t3791 {
    } else {
        t3792 = (t3779 * 0.0_f32);
        t3793 = (t3781 * 0.0_f32);
        t3794 = (t3792 + t3780);
        t3795 = (t3794 + t3793);
        t3796 = !(7.0_f32 > t3795);
        if t3796 {
        } else {
            geometry_contact(
                v,
                w,
                "line",
                [origin[0], origin[1], origin[2]],
                Some([0.0_f32, 1.0_f32, 0.0_f32]),
                Response {
                    thickness: 0.30000001192092896_f32,
                    friction: 1.5_f32,
                    bounce: 0.20000000298023224_f32,
                    correction: 0.20000000298023224_f32,
                },
                0,
            );
            t3797 = !(t3795 > 3.5_f32);
            if t3797 {
            } else {
                t3798 = !(5.5_f32 > t3795);
                if t3798 {
                } else {
                    t3799 = (axis[0] * 1.399999976158142_f32);
                    t3800 = (axis[1] * 1.399999976158142_f32);
                    t3801 = (axis[2] * 1.399999976158142_f32);
                    t3802 = (t3799 + origin[0]);
                    t3803 = (t3800 + origin[1]);
                    t3804 = (t3801 + origin[2]);
                    geometry_contact(
                        v,
                        w,
                        "line",
                        [t3802, t3803, t3804],
                        Some([0.0_f32, 1.0_f32, 0.0_f32]),
                        Response {
                            thickness: 0.30000001192092896_f32,
                            friction: 1.5_f32,
                            bounce: 0.20000000298023224_f32,
                            correction: 0.20000000298023224_f32,
                        },
                        0,
                    );
                }
            }
            t3811 = !(t3795 > 2.5_f32);
            if t3811 {
            } else {
                t3812 = !(4.5_f32 > t3795);
                if t3812 {
                } else {
                    t3813 = (axis[0] * 1.399999976158142_f32);
                    t3814 = (axis[1] * 1.399999976158142_f32);
                    t3815 = (axis[2] * 1.399999976158142_f32);
                    t3816 = (t3813 + origin[0]);
                    t3817 = (t3814 + origin[1]);
                    t3818 = (t3815 + origin[2]);
                    geometry_contact(
                        v,
                        w,
                        "line",
                        [t3816, t3817, t3818],
                        Some([0.0_f32, 1.0_f32, 0.0_f32]),
                        Response {
                            thickness: 0.30000001192092896_f32,
                            friction: 1.5_f32,
                            bounce: 0.20000000298023224_f32,
                            correction: 0.20000000298023224_f32,
                        },
                        0,
                    );
                }
            }
            t3825 = (t3782 * 1.399999976158142_f32);
            t3826 = (t3783 * 1.399999976158142_f32);
            t3827 = (t3784 * 1.399999976158142_f32);
            t3828 = (0.0_f32 * 3.5_f32);
            t3829 = (1.0_f32 * 3.5_f32);
            t3830 = (0.0_f32 * 3.5_f32);
            t3831 = (t3828 + origin[0]);
            t3832 = (t3829 + origin[1]);
            t3833 = (t3830 + origin[2]);
            t3834 = (t3825 + t3831);
            t3835 = (t3826 + t3832);
            t3836 = (t3827 + t3833);
            geometry_contact(
                v,
                w,
                "point",
                [t3834, t3835, t3836],
                None,
                Response {
                    thickness: 0.30000001192092896_f32,
                    friction: 1.5_f32,
                    bounce: 0.20000000298023224_f32,
                    correction: 0.20000000298023224_f32,
                },
                0,
            );
            t3837 = (t3782 * 1.399999976158142_f32);
            t3838 = (t3783 * 1.399999976158142_f32);
            t3839 = (t3784 * 1.399999976158142_f32);
            t3840 = (0.0_f32 * 2.5_f32);
            t3841 = (1.0_f32 * 2.5_f32);
            t3842 = (0.0_f32 * 2.5_f32);
            t3843 = (t3840 + origin[0]);
            t3844 = (t3841 + origin[1]);
            t3845 = (t3842 + origin[2]);
            t3846 = (t3843 - t3837);
            t3847 = (t3844 - t3838);
            t3848 = (t3845 - t3839);
            geometry_contact(
                v,
                w,
                "point",
                [t3846, t3847, t3848],
                None,
                Response {
                    thickness: 0.30000001192092896_f32,
                    friction: 1.5_f32,
                    bounce: 0.20000000298023224_f32,
                    correction: 0.20000000298023224_f32,
                },
                0,
            );
        }
    }
    return;
}
fn kind_22(v: &mut Vehicle, w: &mut World, origin: V3, axis: V3, scratch: &mut V3) {
    let mut t3849: f32 = 0.0;
    let mut t3850: f32 = 0.0;
    let mut t3851: f32 = 0.0;
    let mut t3855: f32 = 0.0;
    let mut t3856: f32 = 0.0;
    let mut t3857: f32 = 0.0;
    let mut t3858: f32 = 0.0;
    let mut t3859: f32 = 0.0;
    let mut t3860: f32 = 0.0;
    let mut t3861: bool = false;
    let mut t3862: f32 = 0.0;
    let mut t3863: f32 = 0.0;
    let mut t3864: f32 = 0.0;
    let mut t3865: f32 = 0.0;
    let mut t3866: f32 = 0.0;
    let mut t3867: f32 = 0.0;
    let mut t3868: f32 = 0.0;
    let mut t3869: f32 = 0.0;
    let mut t3870: f32 = 0.0;
    let mut t3871: f32 = 0.0;
    let mut t3872: f32 = 0.0;
    let mut t3873: f32 = 0.0;
    let mut t3874: f32 = 0.0;
    let mut t3875: f32 = 0.0;
    let mut t3876: f32 = 0.0;
    let mut t3877: f32 = 0.0;
    let mut t3878: f32 = 0.0;
    let mut t3879: f32 = 0.0;
    let mut t3880: f32 = 0.0;
    let mut t3881: f32 = 0.0;
    let mut t3882: f32 = 0.0;
    let mut t3883: f32 = 0.0;
    let mut t3884: f32 = 0.0;
    let mut t3885: f32 = 0.0;
    let mut t3886: f32 = 0.0;
    let mut t3887: f32 = 0.0;
    let mut t3888: f32 = 0.0;
    let mut t3889: f32 = 0.0;
    let mut t3890: f32 = 0.0;
    let mut t3891: f32 = 0.0;
    let mut t3892: f32 = 0.0;
    let mut t3893: f32 = 0.0;
    let mut t3894: f32 = 0.0;
    let mut t3895: f32 = 0.0;
    let mut t3896: f32 = 0.0;
    let mut t3897: bool = false;
    let mut t3910: f32 = 0.0;
    let mut t3911: f32 = 0.0;
    let mut t3912: f32 = 0.0;
    let mut t3913: f32 = 0.0;
    let mut t3914: f32 = 0.0;
    let mut t3915: f32 = 0.0;
    let mut t3916: f32 = 0.0;
    let mut t3917: f32 = 0.0;
    let mut t3918: f32 = 0.0;
    let mut t3919: f32 = 0.0;
    let mut t3920: f32 = 0.0;
    let mut t3921: f32 = 0.0;
    let mut t3922: f32 = 0.0;
    let mut t3923: f32 = 0.0;
    let mut t3924: f32 = 0.0;
    let mut t3925: f32 = 0.0;
    let mut t3926: f32 = 0.0;
    let mut t3927: f32 = 0.0;
    let mut t3928: f32 = 0.0;
    let mut t3929: f32 = 0.0;
    let mut t3930: f32 = 0.0;
    let mut t3931: f32 = 0.0;
    let mut t3932: f32 = 0.0;
    let mut t3933: f32 = 0.0;
    let mut t3934: bool = false;
    let mut t3898: f32 = 0.0;
    let mut t3899: f32 = 0.0;
    let mut t3900: f32 = 0.0;
    let mut t3901: f32 = 0.0;
    let mut t3902: f32 = 0.0;
    let mut t3903: f32 = 0.0;
    let mut t3904: f32 = 0.0;
    let mut t3905: f32 = 0.0;
    let mut t3906: f32 = 0.0;
    let mut t3907: f32 = 0.0;
    let mut t3908: f32 = 0.0;
    let mut t3909: f32 = 0.0;
    let mut t3935: bool = false;
    let mut t3936: bool = false;
    let mut t3950: f32 = 0.0;
    let mut t3951: f32 = 0.0;
    let mut t3952: f32 = 0.0;
    let mut t3953: f32 = 0.0;
    let mut t3954: f32 = 0.0;
    let mut t3955: f32 = 0.0;
    let mut t3956: f32 = 0.0;
    let mut t3957: f32 = 0.0;
    let mut t3958: f32 = 0.0;
    let mut t3959: f32 = 0.0;
    let mut t3960: f32 = 0.0;
    let mut t3961: f32 = 0.0;
    let mut t3937: bool = false;
    t3849 = (v.state.vec(0x58)[0] - origin[0]);
    t3850 = (v.state.vec(0x58)[1] - origin[1]);
    t3851 = (v.state.vec(0x58)[2] - origin[2]);
    t3855 = (t3849 * t3849);
    t3856 = (t3851 * t3851);
    t3857 = (t3855 + t3856);
    t3858 = v.param(24);
    t3859 = (t3858 + 9.399999618530273_f32);
    t3860 = (t3859 * t3859);
    t3861 = !(t3860 > t3857);
    if t3861 {
    } else {
        scratch[0] = axis[0];
        scratch[1] = axis[1];
        scratch[2] = axis[2];
        t3862 = (axis[1] * 0.0_f32);
        t3863 = (axis[0] * 0.0_f32);
        t3864 = (axis[2] * 0.0_f32);
        t3865 = (axis[2] - t3862);
        t3866 = (t3862 - axis[0]);
        t3867 = (t3863 - t3864);
        t3868 = (t3865 * t3865);
        t3869 = (t3867 * t3867);
        t3870 = (t3869 + t3868);
        t3871 = (t3866 * t3866);
        t3872 = (t3870 + t3871);
        t3873 = sqrt(t3872);
        t3874 = (t3873 + 0.0010000000474974513_f32);
        t3875 = (t3865 / t3874);
        t3876 = (t3867 / t3874);
        t3877 = (t3866 / t3874);
        t3878 = (t3875 * axis[1]);
        t3879 = (t3876 * axis[0]);
        t3880 = (t3875 * axis[2]);
        t3881 = (t3879 - t3878);
        t3882 = (t3876 * axis[2]);
        t3883 = (t3877 * axis[1]);
        t3884 = (t3877 * axis[0]);
        t3885 = (t3883 - t3882);
        t3886 = (t3880 - t3884);
        t3887 = (t3850 * t3886);
        t3888 = (t3849 * t3885);
        t3889 = (t3849 * axis[0]);
        t3890 = (t3887 + t3888);
        t3891 = (t3850 * axis[1]);
        t3892 = (t3889 + t3891);
        t3893 = (t3851 * t3881);
        t3894 = (t3851 * axis[2]);
        t3895 = (t3890 + t3893);
        t3896 = (t3892 + t3894);
        t3897 = !(12.0_f32 > t3895);
        if t3897 {
        } else {
            t3898 = (axis[0] * 9.0_f32);
            t3899 = (axis[1] * 9.0_f32);
            t3900 = (axis[2] * 9.0_f32);
            t3901 = (origin[0] - t3898);
            t3902 = (origin[1] - t3899);
            t3903 = (origin[2] - t3900);
            geometry_contact(
                v,
                w,
                "line",
                [t3901, t3902, t3903],
                Some([t3885, t3886, t3881]),
                Response {
                    thickness: 0.4000000059604645_f32,
                    friction: 1.0_f32,
                    bounce: 1.2000000476837158_f32,
                    correction: 1.0_f32,
                },
                0,
            );
            t3904 = (axis[0] * 9.0_f32);
            t3905 = (axis[1] * 9.0_f32);
            t3906 = (axis[2] * 9.0_f32);
            t3907 = (t3904 + origin[0]);
            t3908 = (t3905 + origin[1]);
            t3909 = (t3906 + origin[2]);
            geometry_contact(
                v,
                w,
                "line",
                [t3907, t3908, t3909],
                Some([t3885, t3886, t3881]),
                Response {
                    thickness: 0.4000000059604645_f32,
                    friction: 1.0_f32,
                    bounce: 1.2000000476837158_f32,
                    correction: 1.0_f32,
                },
                0,
            );
        }
        t3910 = (t3885 * 12.0_f32);
        t3911 = (t3886 * 12.0_f32);
        t3912 = (t3881 * 12.0_f32);
        t3913 = (axis[0] * 9.0_f32);
        t3914 = (axis[1] * 9.0_f32);
        t3915 = (axis[2] * 9.0_f32);
        t3916 = (t3913 + origin[0]);
        t3917 = (t3914 + origin[1]);
        t3918 = (t3915 + origin[2]);
        t3919 = (t3910 + t3916);
        t3920 = (t3911 + t3917);
        t3921 = (t3912 + t3918);
        geometry_contact(
            v,
            w,
            "point",
            [t3919, t3920, t3921],
            None,
            Response {
                thickness: 0.4000000059604645_f32,
                friction: 1.0_f32,
                bounce: 1.2000000476837158_f32,
                correction: 1.0_f32,
            },
            0,
        );
        t3922 = (t3885 * 12.0_f32);
        t3923 = (t3886 * 12.0_f32);
        t3924 = (t3881 * 12.0_f32);
        t3925 = (axis[0] * 9.0_f32);
        t3926 = (axis[1] * 9.0_f32);
        t3927 = (axis[2] * 9.0_f32);
        t3928 = (origin[0] - t3925);
        t3929 = (origin[1] - t3926);
        t3930 = (origin[2] - t3927);
        t3931 = (t3922 + t3928);
        t3932 = (t3923 + t3929);
        t3933 = (t3924 + t3930);
        geometry_contact(
            v,
            w,
            "point",
            [t3931, t3932, t3933],
            None,
            Response {
                thickness: 0.4000000059604645_f32,
                friction: 1.0_f32,
                bounce: 1.2000000476837158_f32,
                correction: 1.0_f32,
            },
            0,
        );
        t3934 = !(9.0_f32 > t3896);
        if t3934 {
        } else {
            t3935 = !(t3896 > -9.0_f32);
            if t3935 {
            } else {
                t3936 = !(11.699999809265137_f32 > t3895);
                if t3936 {
                } else {
                    t3937 = !(t3895 > 8.300000190734863_f32);
                    if t3937 {
                    } else {
                        geometry_contact(
                            v,
                            w,
                            "plane",
                            [origin[0], origin[1], origin[2]],
                            Some([t3875, t3876, t3877]),
                            Response {
                                thickness: 0.20000000298023224_f32,
                                friction: 1.0_f32,
                                bounce: 1.2000000476837158_f32,
                                correction: 1.0_f32,
                            },
                            0,
                        );
                    }
                }
                t3950 = (t3885 * 11.699999809265137_f32);
                t3951 = (t3886 * 11.699999809265137_f32);
                t3952 = (t3881 * 11.699999809265137_f32);
                t3953 = (t3950 + origin[0]);
                t3954 = (t3951 + origin[1]);
                t3955 = (t3952 + origin[2]);
                geometry_contact(
                    v,
                    w,
                    "line",
                    [t3953, t3954, t3955],
                    Some([axis[0], axis[1], axis[2]]),
                    Response {
                        thickness: 0.20000000298023224_f32,
                        friction: 1.0_f32,
                        bounce: 1.2000000476837158_f32,
                        correction: 1.0_f32,
                    },
                    0,
                );
                t3956 = (t3885 * 8.300000190734863_f32);
                t3957 = (t3886 * 8.300000190734863_f32);
                t3958 = (t3881 * 8.300000190734863_f32);
                t3959 = (t3956 + origin[0]);
                t3960 = (t3957 + origin[1]);
                t3961 = (t3958 + origin[2]);
                geometry_contact(
                    v,
                    w,
                    "line",
                    [t3959, t3960, t3961],
                    Some([axis[0], axis[1], axis[2]]),
                    Response {
                        thickness: 0.20000000298023224_f32,
                        friction: 1.0_f32,
                        bounce: 1.2000000476837158_f32,
                        correction: 1.0_f32,
                    },
                    0,
                );
            }
        }
    }
    return;
}
fn kind_23(v: &mut Vehicle, w: &mut World, origin: V3, axis: V3, scratch: &mut V3) {
    let mut t3974: f32 = 0.0;
    let mut t3975: f32 = 0.0;
    let mut t3976: f32 = 0.0;
    let mut t3980: f32 = 0.0;
    let mut t3981: f32 = 0.0;
    let mut t3982: f32 = 0.0;
    let mut t3983: f32 = 0.0;
    let mut t3984: f32 = 0.0;
    let mut t3985: f32 = 0.0;
    let mut t3986: bool = false;
    let mut t3987: f32 = 0.0;
    let mut t3988: f32 = 0.0;
    let mut t3989: f32 = 0.0;
    let mut t3990: f32 = 0.0;
    let mut t3991: f32 = 0.0;
    let mut t3992: f32 = 0.0;
    let mut t3993: f32 = 0.0;
    let mut t3994: f32 = 0.0;
    let mut t3995: f32 = 0.0;
    let mut t3996: f32 = 0.0;
    let mut t3997: f32 = 0.0;
    let mut t3998: f32 = 0.0;
    let mut t3999: f32 = 0.0;
    let mut t4000: f32 = 0.0;
    let mut t4001: f32 = 0.0;
    let mut t4002: f32 = 0.0;
    let mut t4003: f32 = 0.0;
    let mut t4004: f32 = 0.0;
    let mut t4005: f32 = 0.0;
    let mut t4006: f32 = 0.0;
    let mut t4007: f32 = 0.0;
    let mut t4008: f32 = 0.0;
    let mut t4009: f32 = 0.0;
    let mut t4010: f32 = 0.0;
    let mut t4011: f32 = 0.0;
    let mut t4012: f32 = 0.0;
    let mut t4013: f32 = 0.0;
    let mut t4014: f32 = 0.0;
    let mut t4015: f32 = 0.0;
    let mut t4016: f32 = 0.0;
    let mut t4017: f32 = 0.0;
    let mut t4018: f32 = 0.0;
    let mut t4019: f32 = 0.0;
    let mut t4020: f32 = 0.0;
    let mut t4021: f32 = 0.0;
    let mut t4022: bool = false;
    let mut t4037: f32 = 0.0;
    let mut t4038: f32 = 0.0;
    let mut t4039: f32 = 0.0;
    let mut t4040: f32 = 0.0;
    let mut t4041: f32 = 0.0;
    let mut t4042: f32 = 0.0;
    let mut t4043: f32 = 0.0;
    let mut t4044: f32 = 0.0;
    let mut t4045: f32 = 0.0;
    let mut t4046: f32 = 0.0;
    let mut t4047: f32 = 0.0;
    let mut t4048: f32 = 0.0;
    let mut t4049: f32 = 0.0;
    let mut t4050: f32 = 0.0;
    let mut t4051: f32 = 0.0;
    let mut t4052: f32 = 0.0;
    let mut t4053: f32 = 0.0;
    let mut t4054: f32 = 0.0;
    let mut t4055: f32 = 0.0;
    let mut t4056: f32 = 0.0;
    let mut t4057: f32 = 0.0;
    let mut t4058: f32 = 0.0;
    let mut t4059: f32 = 0.0;
    let mut t4060: f32 = 0.0;
    let mut t4061: f32 = 0.0;
    let mut t4062: f32 = 0.0;
    let mut t4063: f32 = 0.0;
    let mut t4064: f32 = 0.0;
    let mut t4065: f32 = 0.0;
    let mut t4066: f32 = 0.0;
    let mut t4023: bool = false;
    let mut t4025: f32 = 0.0;
    let mut t4026: f32 = 0.0;
    let mut t4027: f32 = 0.0;
    let mut t4028: f32 = 0.0;
    let mut t4029: f32 = 0.0;
    let mut t4030: f32 = 0.0;
    let mut t4031: f32 = 0.0;
    let mut t4032: f32 = 0.0;
    let mut t4033: f32 = 0.0;
    let mut t4034: f32 = 0.0;
    let mut t4035: f32 = 0.0;
    let mut t4036: f32 = 0.0;
    let mut t4024: bool = false;
    t3974 = (v.state.vec(0x58)[0] - origin[0]);
    t3975 = (v.state.vec(0x58)[1] - origin[1]);
    t3976 = (v.state.vec(0x58)[2] - origin[2]);
    t3980 = (t3974 * t3974);
    t3981 = (t3976 * t3976);
    t3982 = (t3980 + t3981);
    t3983 = v.param(24);
    t3984 = (t3983 + 3.0_f32);
    t3985 = (t3984 * t3984);
    t3986 = !(t3985 > t3982);
    if t3986 {
    } else {
        scratch[0] = axis[0];
        scratch[1] = axis[1];
        scratch[2] = axis[2];
        t3987 = (axis[1] * 0.0_f32);
        t3988 = (axis[0] * 0.0_f32);
        t3989 = (axis[2] * 0.0_f32);
        t3990 = (axis[2] - t3987);
        t3991 = (t3987 - axis[0]);
        t3992 = (t3988 - t3989);
        t3993 = (t3990 * t3990);
        t3994 = (t3992 * t3992);
        t3995 = (t3994 + t3993);
        t3996 = (t3991 * t3991);
        t3997 = (t3995 + t3996);
        t3998 = sqrt(t3997);
        t3999 = (t3998 + 0.0010000000474974513_f32);
        t4000 = (t3990 / t3999);
        t4001 = (t3992 / t3999);
        t4002 = (t3991 / t3999);
        t4003 = (t4000 * axis[1]);
        t4004 = (t4001 * axis[0]);
        t4005 = (t4000 * axis[2]);
        t4006 = (t4004 - t4003);
        t4007 = (t4001 * axis[2]);
        t4008 = (t4002 * axis[1]);
        t4009 = (t4002 * axis[0]);
        t4010 = (t4008 - t4007);
        t4011 = (t4005 - t4009);
        t4012 = (t3974 * axis[0]);
        t4013 = (t3975 * t4011);
        t4014 = (t3974 * t4010);
        t4015 = (t3975 * axis[1]);
        t4016 = (t4013 + t4014);
        t4017 = (t4012 + t4015);
        t4018 = (t3976 * t4006);
        t4019 = (t3976 * axis[2]);
        t4020 = (t4016 + t4018);
        t4021 = (t4017 + t4019);
        t4022 = !(2.0_f32 > t4020);
        if t4022 {
        } else {
            t4023 = !(t4021 > -2.799999952316284_f32);
            if t4023 {
            } else {
                t4024 = !(2.799999952316284_f32 > t4021);
                if t4024 {
                } else {
                    geometry_contact(
                        v,
                        w,
                        "plane",
                        [origin[0], origin[1], origin[2]],
                        Some([t4000, t4001, t4002]),
                        Response {
                            thickness: 0.20000000298023224_f32,
                            friction: 1.5_f32,
                            bounce: 0.5_f32,
                            correction: 0.5_f32,
                        },
                        0,
                    );
                }
            }
            t4025 = (axis[0] * 2.799999952316284_f32);
            t4026 = (axis[1] * 2.799999952316284_f32);
            t4027 = (axis[2] * 2.799999952316284_f32);
            t4028 = (t4025 + origin[0]);
            t4029 = (t4026 + origin[1]);
            t4030 = (t4027 + origin[2]);
            geometry_contact(
                v,
                w,
                "line",
                [t4028, t4029, t4030],
                Some([t4010, t4011, t4006]),
                Response {
                    thickness: 0.20000000298023224_f32,
                    friction: 1.5_f32,
                    bounce: 0.5_f32,
                    correction: 0.5_f32,
                },
                0,
            );
            t4031 = (axis[0] * 2.799999952316284_f32);
            t4032 = (axis[1] * 2.799999952316284_f32);
            t4033 = (axis[2] * 2.799999952316284_f32);
            t4034 = (origin[0] - t4031);
            t4035 = (origin[1] - t4032);
            t4036 = (origin[2] - t4033);
            geometry_contact(
                v,
                w,
                "line",
                [t4034, t4035, t4036],
                Some([t4010, t4011, t4006]),
                Response {
                    thickness: 0.20000000298023224_f32,
                    friction: 1.5_f32,
                    bounce: 0.5_f32,
                    correction: 0.5_f32,
                },
                0,
            );
        }
        t4037 = (t4010 * 2.0_f32);
        t4038 = (t4011 * 2.0_f32);
        t4039 = (t4006 * 2.0_f32);
        t4040 = (t4037 + origin[0]);
        t4041 = (t4038 + origin[1]);
        t4042 = (t4039 + origin[2]);
        geometry_contact(
            v,
            w,
            "line",
            [t4040, t4041, t4042],
            Some([axis[0], axis[1], axis[2]]),
            Response {
                thickness: 0.20000000298023224_f32,
                friction: 1.5_f32,
                bounce: 0.5_f32,
                correction: 0.5_f32,
            },
            0,
        );
        t4043 = (axis[0] * 2.799999952316284_f32);
        t4044 = (axis[1] * 2.799999952316284_f32);
        t4045 = (axis[2] * 2.799999952316284_f32);
        t4046 = (t4010 * 2.0_f32);
        t4047 = (t4011 * 2.0_f32);
        t4048 = (t4006 * 2.0_f32);
        t4049 = (t4046 + origin[0]);
        t4050 = (t4047 + origin[1]);
        t4051 = (t4048 + origin[2]);
        t4052 = (t4043 + t4049);
        t4053 = (t4044 + t4050);
        t4054 = (t4045 + t4051);
        geometry_contact(
            v,
            w,
            "point",
            [t4052, t4053, t4054],
            None,
            Response {
                thickness: 0.20000000298023224_f32,
                friction: 1.5_f32,
                bounce: 0.5_f32,
                correction: 0.5_f32,
            },
            0,
        );
        t4055 = (axis[0] * 2.799999952316284_f32);
        t4056 = (axis[1] * 2.799999952316284_f32);
        t4057 = (axis[2] * 2.799999952316284_f32);
        t4058 = (t4010 * 2.0_f32);
        t4059 = (t4011 * 2.0_f32);
        t4060 = (t4006 * 2.0_f32);
        t4061 = (t4058 + origin[0]);
        t4062 = (t4059 + origin[1]);
        t4063 = (t4060 + origin[2]);
        t4064 = (t4061 - t4055);
        t4065 = (t4062 - t4056);
        t4066 = (t4063 - t4057);
        geometry_contact(
            v,
            w,
            "point",
            [t4064, t4065, t4066],
            None,
            Response {
                thickness: 0.20000000298023224_f32,
                friction: 1.5_f32,
                bounce: 0.5_f32,
                correction: 0.5_f32,
            },
            0,
        );
    }
    return;
}
fn kind_24(v: &mut Vehicle, w: &mut World, origin: V3, axis: V3, scratch: &mut V3) {
    let mut t4067: f32 = 0.0;
    let mut t4068: f32 = 0.0;
    let mut t4069: f32 = 0.0;
    let mut t4073: f32 = 0.0;
    let mut t4074: f32 = 0.0;
    let mut t4075: f32 = 0.0;
    let mut t4076: f32 = 0.0;
    let mut t4077: f32 = 0.0;
    let mut t4078: f32 = 0.0;
    let mut t4079: bool = false;
    let mut t4080: f32 = 0.0;
    let mut t4081: f32 = 0.0;
    let mut t4082: f32 = 0.0;
    let mut t4083: f32 = 0.0;
    let mut t4084: bool = false;
    let mut t4085: f32 = 0.0;
    let mut t4086: f32 = 0.0;
    let mut t4087: f32 = 0.0;
    let mut t4088: f32 = 0.0;
    let mut t4089: f32 = 0.0;
    let mut t4090: f32 = 0.0;
    t4067 = (v.state.vec(0x58)[0] - origin[0]);
    t4068 = (v.state.vec(0x58)[1] - origin[1]);
    t4069 = (v.state.vec(0x58)[2] - origin[2]);
    t4073 = (t4067 * t4067);
    t4074 = (t4069 * t4069);
    t4075 = (t4073 + t4074);
    t4076 = v.param(24);
    t4077 = (t4076 + 0.699999988079071_f32);
    t4078 = (t4077 * t4077);
    t4079 = !(t4078 > t4075);
    if t4079 {
    } else {
        t4080 = (t4067 * 0.0_f32);
        t4081 = (t4069 * 0.0_f32);
        t4082 = (t4080 + t4068);
        t4083 = (t4082 + t4081);
        t4084 = !(1.7000000476837158_f32 > t4083);
        if t4084 {
        } else {
            geometry_contact(
                v,
                w,
                "line",
                [origin[0], origin[1], origin[2]],
                Some([0.0_f32, 1.0_f32, 0.0_f32]),
                Response {
                    thickness: 0.699999988079071_f32,
                    friction: 1.5_f32,
                    bounce: 1.5_f32,
                    correction: 1.0_f32,
                },
                0,
            );
        }
        t4085 = (0.0_f32 * 1.7000000476837158_f32);
        t4086 = (1.0_f32 * 1.7000000476837158_f32);
        t4087 = (0.0_f32 * 1.7000000476837158_f32);
        t4088 = (t4085 + origin[0]);
        t4089 = (t4086 + origin[1]);
        t4090 = (t4087 + origin[2]);
        geometry_contact(
            v,
            w,
            "point",
            [t4088, t4089, t4090],
            None,
            Response {
                thickness: 0.699999988079071_f32,
                friction: 1.5_f32,
                bounce: 1.5_f32,
                correction: 1.0_f32,
            },
            0,
        );
    }
    return;
}
fn kind_25(v: &mut Vehicle, w: &mut World, origin: V3, axis: V3, scratch: &mut V3) {
    let mut t4091: f32 = 0.0;
    let mut t4092: f32 = 0.0;
    let mut t4093: f32 = 0.0;
    let mut t4097: f32 = 0.0;
    let mut t4098: f32 = 0.0;
    let mut t4099: f32 = 0.0;
    let mut t4100: f32 = 0.0;
    let mut t4101: f32 = 0.0;
    let mut t4102: f32 = 0.0;
    let mut t4103: bool = false;
    let mut t4104: f32 = 0.0;
    let mut t4105: f32 = 0.0;
    let mut t4106: f32 = 0.0;
    let mut t4107: f32 = 0.0;
    let mut t4108: bool = false;
    t4091 = (v.state.vec(0x58)[0] - origin[0]);
    t4092 = (v.state.vec(0x58)[1] - origin[1]);
    t4093 = (v.state.vec(0x58)[2] - origin[2]);
    t4097 = (t4091 * t4091);
    t4098 = (t4093 * t4093);
    t4099 = (t4097 + t4098);
    t4100 = v.param(24);
    t4101 = (t4100 + 2.799999952316284_f32);
    t4102 = (t4101 * t4101);
    t4103 = !(t4102 > t4099);
    if t4103 {
    } else {
        t4104 = (t4091 * 0.0_f32);
        t4105 = (t4093 * 0.0_f32);
        t4106 = (t4104 + t4092);
        t4107 = (t4106 + t4105);
        t4108 = !(1.7000000476837158_f32 > t4107);
        if t4108 {
        } else {
            geometry_contact(
                v,
                w,
                "line",
                [origin[0], origin[1], origin[2]],
                Some([0.0_f32, 1.0_f32, 0.0_f32]),
                Response {
                    thickness: 0.699999988079071_f32,
                    friction: 1.0_f32,
                    bounce: 0.10000000149011612_f32,
                    correction: 0.009999999776482582_f32,
                },
                0,
            );
        }
    }
    return;
}
fn kind_26(v: &mut Vehicle, w: &mut World, origin: V3, axis: V3, scratch: &mut V3) {
    let mut t4109: f32 = 0.0;
    let mut t4110: f32 = 0.0;
    let mut t4111: f32 = 0.0;
    let mut t4115: f32 = 0.0;
    let mut t4116: f32 = 0.0;
    let mut t4117: f32 = 0.0;
    let mut t4118: f32 = 0.0;
    let mut t4119: f32 = 0.0;
    let mut t4120: f32 = 0.0;
    let mut t4121: bool = false;
    let mut t4122: f32 = 0.0;
    let mut t4123: f32 = 0.0;
    let mut t4124: f32 = 0.0;
    let mut t4125: f32 = 0.0;
    let mut t4126: bool = false;
    let mut t4127: f32 = 0.0;
    let mut t4128: f32 = 0.0;
    let mut t4129: f32 = 0.0;
    let mut t4130: f32 = 0.0;
    let mut t4131: f32 = 0.0;
    let mut t4132: f32 = 0.0;
    t4109 = (v.state.vec(0x58)[0] - origin[0]);
    t4110 = (v.state.vec(0x58)[1] - origin[1]);
    t4111 = (v.state.vec(0x58)[2] - origin[2]);
    t4115 = (t4109 * t4109);
    t4116 = (t4111 * t4111);
    t4117 = (t4115 + t4116);
    t4118 = v.param(24);
    t4119 = (t4118 + 0.20000000298023224_f32);
    t4120 = (t4119 * t4119);
    t4121 = !(t4120 > t4117);
    if t4121 {
    } else {
        t4122 = (t4109 * 0.0_f32);
        t4123 = (t4111 * 0.0_f32);
        t4124 = (t4122 + t4110);
        t4125 = (t4124 + t4123);
        t4126 = !(5.0_f32 > t4125);
        if t4126 {
        } else {
            geometry_contact(
                v,
                w,
                "line",
                [origin[0], origin[1], origin[2]],
                Some([0.0_f32, 1.0_f32, 0.0_f32]),
                Response {
                    thickness: 0.20000000298023224_f32,
                    friction: 1.5_f32,
                    bounce: 1.2000000476837158_f32,
                    correction: 1.0_f32,
                },
                0,
            );
        }
        t4127 = (0.0_f32 * 5.0_f32);
        t4128 = (1.0_f32 * 5.0_f32);
        t4129 = (0.0_f32 * 5.0_f32);
        t4130 = (t4127 + origin[0]);
        t4131 = (t4128 + origin[1]);
        t4132 = (t4129 + origin[2]);
        geometry_contact(
            v,
            w,
            "point",
            [t4130, t4131, t4132],
            None,
            Response {
                thickness: 0.20000000298023224_f32,
                friction: 1.5_f32,
                bounce: 1.2000000476837158_f32,
                correction: 1.0_f32,
            },
            0,
        );
    }
    return;
}
fn kind_27(v: &mut Vehicle, w: &mut World, origin: V3, axis: V3, scratch: &mut V3) {
    let mut t4133: f32 = 0.0;
    let mut t4134: f32 = 0.0;
    let mut t4135: f32 = 0.0;
    let mut t4139: f32 = 0.0;
    let mut t4140: f32 = 0.0;
    let mut t4141: f32 = 0.0;
    let mut t4142: f32 = 0.0;
    let mut t4143: f32 = 0.0;
    let mut t4144: f32 = 0.0;
    let mut t4145: bool = false;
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
    let mut t4181: bool = false;
    let mut t4183: bool = false;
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
    let mut t4182: bool = false;
    let mut t4184: bool = false;
    t4133 = (v.state.vec(0x58)[0] - origin[0]);
    t4134 = (v.state.vec(0x58)[1] - origin[1]);
    t4135 = (v.state.vec(0x58)[2] - origin[2]);
    t4139 = (t4133 * t4133);
    t4140 = (t4135 * t4135);
    t4141 = (t4139 + t4140);
    t4142 = v.param(24);
    t4143 = (t4142 + 8.5_f32);
    t4144 = (t4143 * t4143);
    t4145 = !(t4144 > t4141);
    if t4145 {
    } else {
        scratch[0] = axis[0];
        scratch[1] = axis[1];
        scratch[2] = axis[2];
        t4146 = (axis[1] * 0.0_f32);
        t4147 = (axis[0] * 0.0_f32);
        t4148 = (axis[2] * 0.0_f32);
        t4149 = (axis[2] - t4146);
        t4150 = (t4146 - axis[0]);
        t4151 = (t4147 - t4148);
        t4152 = (t4149 * t4149);
        t4153 = (t4151 * t4151);
        t4154 = (t4153 + t4152);
        t4155 = (t4150 * t4150);
        t4156 = (t4154 + t4155);
        t4157 = sqrt(t4156);
        t4158 = (t4157 + 0.0010000000474974513_f32);
        t4159 = (t4149 / t4158);
        t4160 = (t4151 / t4158);
        t4161 = (t4150 / t4158);
        t4162 = (t4159 * axis[1]);
        t4163 = (t4159 * axis[2]);
        t4164 = (t4161 * axis[1]);
        t4165 = (t4160 * axis[0]);
        t4166 = (t4165 - t4162);
        t4167 = (t4161 * axis[0]);
        t4168 = (t4163 - t4167);
        t4169 = (t4160 * axis[2]);
        t4170 = (t4164 - t4169);
        t4171 = (t4134 * axis[1]);
        t4172 = (t4133 * t4159);
        t4173 = (t4134 * t4160);
        t4174 = (t4133 * axis[0]);
        t4175 = (t4173 + t4172);
        t4176 = (t4135 * axis[2]);
        t4177 = (t4135 * t4161);
        t4178 = (t4174 + t4171);
        t4179 = (t4175 + t4177);
        t4180 = (t4178 + t4176);
        t4181 = !(t4179 > -6.0_f32);
        if t4181 {
        } else {
            t4182 = !(6.0_f32 > t4179);
            if t4182 {
            } else {
                geometry_contact(
                    v,
                    w,
                    "plane",
                    [origin[0], origin[1], origin[2]],
                    Some([axis[0], axis[1], axis[2]]),
                    Response {
                        thickness: 6.0_f32,
                        friction: 1.0_f32,
                        bounce: 1.5_f32,
                        correction: 1.0_f32,
                    },
                    0,
                );
            }
        }
        t4183 = !(t4180 > -6.0_f32);
        if t4183 {
        } else {
            t4184 = !(6.0_f32 > t4180);
            if t4184 {
            } else {
                geometry_contact(
                    v,
                    w,
                    "plane",
                    [origin[0], origin[1], origin[2]],
                    Some([t4159, t4160, t4161]),
                    Response {
                        thickness: 6.0_f32,
                        friction: 1.0_f32,
                        bounce: 1.5_f32,
                        correction: 1.0_f32,
                    },
                    0,
                );
            }
        }
        t4185 = (axis[0] * 6.0_f32);
        t4186 = (axis[1] * 6.0_f32);
        t4187 = (axis[2] * 6.0_f32);
        t4188 = (t4159 * 6.0_f32);
        t4189 = (t4160 * 6.0_f32);
        t4190 = (t4161 * 6.0_f32);
        t4191 = (t4188 + origin[0]);
        t4192 = (t4189 + origin[1]);
        t4193 = (t4190 + origin[2]);
        t4194 = (t4185 + t4191);
        t4195 = (t4186 + t4192);
        t4196 = (t4187 + t4193);
        geometry_contact(
            v,
            w,
            "line",
            [t4194, t4195, t4196],
            Some([t4170, t4168, t4166]),
            Response {
                thickness: 0.0_f32,
                friction: 1.0_f32,
                bounce: 1.5_f32,
                correction: 1.0_f32,
            },
            0,
        );
        t4197 = (axis[0] * 6.0_f32);
        t4198 = (axis[1] * 6.0_f32);
        t4199 = (axis[2] * 6.0_f32);
        t4200 = (t4159 * 6.0_f32);
        t4201 = (t4160 * 6.0_f32);
        t4202 = (t4161 * 6.0_f32);
        t4203 = (origin[0] - t4200);
        t4204 = (origin[1] - t4201);
        t4205 = (origin[2] - t4202);
        t4206 = (t4197 + t4203);
        t4207 = (t4198 + t4204);
        t4208 = (t4199 + t4205);
        geometry_contact(
            v,
            w,
            "line",
            [t4206, t4207, t4208],
            Some([t4170, t4168, t4166]),
            Response {
                thickness: 0.0_f32,
                friction: 1.0_f32,
                bounce: 1.5_f32,
                correction: 1.0_f32,
            },
            0,
        );
        t4209 = (axis[0] * 6.0_f32);
        t4210 = (axis[1] * 6.0_f32);
        t4211 = (axis[2] * 6.0_f32);
        t4212 = (t4159 * 6.0_f32);
        t4213 = (t4160 * 6.0_f32);
        t4214 = (t4161 * 6.0_f32);
        t4215 = (t4212 + origin[0]);
        t4216 = (t4213 + origin[1]);
        t4217 = (t4214 + origin[2]);
        t4218 = (t4215 - t4209);
        t4219 = (t4216 - t4210);
        t4220 = (t4217 - t4211);
        geometry_contact(
            v,
            w,
            "line",
            [t4218, t4219, t4220],
            Some([t4170, t4168, t4166]),
            Response {
                thickness: 0.0_f32,
                friction: 1.0_f32,
                bounce: 1.5_f32,
                correction: 1.0_f32,
            },
            0,
        );
        t4221 = (axis[0] * 6.0_f32);
        t4222 = (axis[1] * 6.0_f32);
        t4223 = (axis[2] * 6.0_f32);
        t4224 = (t4159 * 6.0_f32);
        t4225 = (t4160 * 6.0_f32);
        t4226 = (t4161 * 6.0_f32);
        t4227 = (origin[0] - t4224);
        t4228 = (origin[1] - t4225);
        t4229 = (origin[2] - t4226);
        t4230 = (t4227 - t4221);
        t4231 = (t4228 - t4222);
        t4232 = (t4229 - t4223);
        geometry_contact(
            v,
            w,
            "line",
            [t4230, t4231, t4232],
            Some([t4170, t4168, t4166]),
            Response {
                thickness: 0.0_f32,
                friction: 1.0_f32,
                bounce: 1.5_f32,
                correction: 1.0_f32,
            },
            0,
        );
    }
    return;
}
fn kind_28(v: &mut Vehicle, w: &mut World, origin: V3, axis: V3, scratch: &mut V3) {
    let mut t4233: f32 = 0.0;
    let mut t4234: f32 = 0.0;
    let mut t4235: f32 = 0.0;
    let mut t4239: f32 = 0.0;
    let mut t4240: f32 = 0.0;
    let mut t4241: f32 = 0.0;
    let mut t4242: f32 = 0.0;
    let mut t4243: f32 = 0.0;
    let mut t4244: f32 = 0.0;
    let mut t4245: bool = false;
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
    let mut t4281: bool = false;
    let mut t4283: bool = false;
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
    let mut t4282: bool = false;
    let mut t4284: bool = false;
    t4233 = (v.state.vec(0x58)[0] - origin[0]);
    t4234 = (v.state.vec(0x58)[1] - origin[1]);
    t4235 = (v.state.vec(0x58)[2] - origin[2]);
    t4239 = (t4233 * t4233);
    t4240 = (t4235 * t4235);
    t4241 = (t4239 + t4240);
    t4242 = v.param(24);
    t4243 = (t4242 + 8.5_f32);
    t4244 = (t4243 * t4243);
    t4245 = !(t4244 > t4241);
    if t4245 {
    } else {
        scratch[0] = axis[0];
        scratch[1] = axis[1];
        scratch[2] = axis[2];
        t4246 = (axis[1] * 0.0_f32);
        t4247 = (axis[0] * 0.0_f32);
        t4248 = (axis[2] * 0.0_f32);
        t4249 = (axis[2] - t4246);
        t4250 = (t4246 - axis[0]);
        t4251 = (t4247 - t4248);
        t4252 = (t4249 * t4249);
        t4253 = (t4251 * t4251);
        t4254 = (t4253 + t4252);
        t4255 = (t4250 * t4250);
        t4256 = (t4254 + t4255);
        t4257 = sqrt(t4256);
        t4258 = (t4257 + 0.0010000000474974513_f32);
        t4259 = (t4249 / t4258);
        t4260 = (t4251 / t4258);
        t4261 = (t4250 / t4258);
        t4262 = (t4259 * axis[1]);
        t4263 = (t4259 * axis[2]);
        t4264 = (t4261 * axis[1]);
        t4265 = (t4260 * axis[0]);
        t4266 = (t4265 - t4262);
        t4267 = (t4261 * axis[0]);
        t4268 = (t4263 - t4267);
        t4269 = (t4260 * axis[2]);
        t4270 = (t4264 - t4269);
        t4271 = (t4234 * axis[1]);
        t4272 = (t4233 * t4259);
        t4273 = (t4234 * t4260);
        t4274 = (t4233 * axis[0]);
        t4275 = (t4273 + t4272);
        t4276 = (t4235 * axis[2]);
        t4277 = (t4235 * t4261);
        t4278 = (t4274 + t4271);
        t4279 = (t4275 + t4277);
        t4280 = (t4278 + t4276);
        t4281 = !(t4279 > -3.0_f32);
        if t4281 {
        } else {
            t4282 = !(3.0_f32 > t4279);
            if t4282 {
            } else {
                geometry_contact(
                    v,
                    w,
                    "plane",
                    [origin[0], origin[1], origin[2]],
                    Some([axis[0], axis[1], axis[2]]),
                    Response {
                        thickness: 3.0_f32,
                        friction: 1.0_f32,
                        bounce: 1.5_f32,
                        correction: 1.0_f32,
                    },
                    0,
                );
            }
        }
        t4283 = !(t4280 > -3.0_f32);
        if t4283 {
        } else {
            t4284 = !(3.0_f32 > t4280);
            if t4284 {
            } else {
                geometry_contact(
                    v,
                    w,
                    "plane",
                    [origin[0], origin[1], origin[2]],
                    Some([t4259, t4260, t4261]),
                    Response {
                        thickness: 3.0_f32,
                        friction: 1.0_f32,
                        bounce: 1.5_f32,
                        correction: 1.0_f32,
                    },
                    0,
                );
            }
        }
        t4285 = (axis[0] * 3.0_f32);
        t4286 = (axis[1] * 3.0_f32);
        t4287 = (axis[2] * 3.0_f32);
        t4288 = (t4259 * 3.0_f32);
        t4289 = (t4260 * 3.0_f32);
        t4290 = (t4261 * 3.0_f32);
        t4291 = (t4288 + origin[0]);
        t4292 = (t4289 + origin[1]);
        t4293 = (t4290 + origin[2]);
        t4294 = (t4285 + t4291);
        t4295 = (t4286 + t4292);
        t4296 = (t4287 + t4293);
        geometry_contact(
            v,
            w,
            "line",
            [t4294, t4295, t4296],
            Some([t4270, t4268, t4266]),
            Response {
                thickness: 0.0_f32,
                friction: 1.0_f32,
                bounce: 1.5_f32,
                correction: 1.0_f32,
            },
            0,
        );
        t4297 = (axis[0] * 3.0_f32);
        t4298 = (axis[1] * 3.0_f32);
        t4299 = (axis[2] * 3.0_f32);
        t4300 = (t4259 * 3.0_f32);
        t4301 = (t4260 * 3.0_f32);
        t4302 = (t4261 * 3.0_f32);
        t4303 = (origin[0] - t4300);
        t4304 = (origin[1] - t4301);
        t4305 = (origin[2] - t4302);
        t4306 = (t4297 + t4303);
        t4307 = (t4298 + t4304);
        t4308 = (t4299 + t4305);
        geometry_contact(
            v,
            w,
            "line",
            [t4306, t4307, t4308],
            Some([t4270, t4268, t4266]),
            Response {
                thickness: 0.0_f32,
                friction: 1.0_f32,
                bounce: 1.5_f32,
                correction: 1.0_f32,
            },
            0,
        );
        t4309 = (axis[0] * 3.0_f32);
        t4310 = (axis[1] * 3.0_f32);
        t4311 = (axis[2] * 3.0_f32);
        t4312 = (t4259 * 3.0_f32);
        t4313 = (t4260 * 3.0_f32);
        t4314 = (t4261 * 3.0_f32);
        t4315 = (t4312 + origin[0]);
        t4316 = (t4313 + origin[1]);
        t4317 = (t4314 + origin[2]);
        t4318 = (t4315 - t4309);
        t4319 = (t4316 - t4310);
        t4320 = (t4317 - t4311);
        geometry_contact(
            v,
            w,
            "line",
            [t4318, t4319, t4320],
            Some([t4270, t4268, t4266]),
            Response {
                thickness: 0.0_f32,
                friction: 1.0_f32,
                bounce: 1.5_f32,
                correction: 1.0_f32,
            },
            0,
        );
        t4321 = (axis[0] * 3.0_f32);
        t4322 = (axis[1] * 3.0_f32);
        t4323 = (axis[2] * 3.0_f32);
        t4324 = (t4259 * 3.0_f32);
        t4325 = (t4260 * 3.0_f32);
        t4326 = (t4261 * 3.0_f32);
        t4327 = (origin[0] - t4324);
        t4328 = (origin[1] - t4325);
        t4329 = (origin[2] - t4326);
        t4330 = (t4327 - t4321);
        t4331 = (t4328 - t4322);
        t4332 = (t4329 - t4323);
        geometry_contact(
            v,
            w,
            "line",
            [t4330, t4331, t4332],
            Some([t4270, t4268, t4266]),
            Response {
                thickness: 0.0_f32,
                friction: 1.0_f32,
                bounce: 1.5_f32,
                correction: 1.0_f32,
            },
            0,
        );
    }
    return;
}
fn kind_29(v: &mut Vehicle, w: &mut World, origin: V3, axis: V3, scratch: &mut V3) {
    let mut t4333: f32 = 0.0;
    let mut t4334: f32 = 0.0;
    let mut t4335: f32 = 0.0;
    let mut t4339: f32 = 0.0;
    let mut t4340: f32 = 0.0;
    let mut t4341: f32 = 0.0;
    let mut t4342: f32 = 0.0;
    let mut t4343: f32 = 0.0;
    let mut t4344: f32 = 0.0;
    let mut t4345: bool = false;
    let mut t4346: f32 = 0.0;
    let mut t4347: f32 = 0.0;
    let mut t4348: f32 = 0.0;
    let mut t4349: f32 = 0.0;
    let mut t4350: f32 = 0.0;
    let mut t4351: f32 = 0.0;
    let mut t4352: f32 = 0.0;
    let mut t4353: f32 = 0.0;
    let mut t4354: f32 = 0.0;
    let mut t4355: f32 = 0.0;
    let mut t4356: f32 = 0.0;
    let mut t4357: f32 = 0.0;
    let mut t4358: f32 = 0.0;
    let mut t4359: f32 = 0.0;
    let mut t4360: f32 = 0.0;
    let mut t4361: f32 = 0.0;
    let mut t4362: f32 = 0.0;
    let mut t4363: f32 = 0.0;
    let mut t4364: f32 = 0.0;
    let mut t4365: f32 = 0.0;
    let mut t4366: f32 = 0.0;
    let mut t4367: f32 = 0.0;
    let mut t4368: f32 = 0.0;
    let mut t4369: f32 = 0.0;
    let mut t4370: f32 = 0.0;
    let mut t4371: f32 = 0.0;
    let mut t4372: f32 = 0.0;
    let mut t4373: f32 = 0.0;
    let mut t4374: f32 = 0.0;
    let mut t4375: f32 = 0.0;
    let mut t4376: f32 = 0.0;
    let mut t4377: f32 = 0.0;
    let mut t4378: f32 = 0.0;
    let mut t4379: f32 = 0.0;
    let mut t4380: f32 = 0.0;
    let mut t4381: bool = false;
    let mut t4390: bool = false;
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
    let mut t4412: f32 = 0.0;
    let mut t4413: f32 = 0.0;
    let mut t4414: f32 = 0.0;
    let mut t4415: f32 = 0.0;
    let mut t4416: f32 = 0.0;
    let mut t4417: f32 = 0.0;
    let mut t4418: f32 = 0.0;
    let mut t4419: f32 = 0.0;
    let mut t4382: bool = false;
    let mut t4391: f32 = 0.0;
    let mut t4392: f32 = 0.0;
    let mut t4393: f32 = 0.0;
    let mut t4394: f32 = 0.0;
    let mut t4395: f32 = 0.0;
    let mut t4396: f32 = 0.0;
    let mut t4397: f32 = 0.0;
    let mut t4398: f32 = 0.0;
    let mut t4399: f32 = 0.0;
    let mut t4383: bool = false;
    let mut t4384: f32 = 0.0;
    let mut t4385: f32 = 0.0;
    let mut t4386: f32 = 0.0;
    let mut t4387: f32 = 0.0;
    let mut t4388: f32 = 0.0;
    let mut t4389: f32 = 0.0;
    t4333 = (v.state.vec(0x58)[0] - origin[0]);
    t4334 = (v.state.vec(0x58)[1] - origin[1]);
    t4335 = (v.state.vec(0x58)[2] - origin[2]);
    t4339 = (t4333 * t4333);
    t4340 = (t4335 * t4335);
    t4341 = (t4339 + t4340);
    t4342 = v.param(24);
    t4343 = (t4342 + 3.0_f32);
    t4344 = (t4343 * t4343);
    t4345 = !(t4344 > t4341);
    if t4345 {
    } else {
        scratch[0] = axis[0];
        scratch[1] = axis[1];
        t4346 = (axis[1] * 0.0_f32);
        scratch[2] = axis[2];
        t4347 = (axis[0] * 0.0_f32);
        t4348 = (t4346 - axis[0]);
        t4349 = (axis[2] * 0.0_f32);
        t4350 = (axis[2] - t4346);
        t4351 = (t4347 - t4349);
        t4352 = (t4348 * t4348);
        t4353 = (t4350 * t4350);
        t4354 = (t4351 * t4351);
        t4355 = (t4353 + t4354);
        t4356 = (t4355 + t4352);
        t4357 = sqrt(t4356);
        t4358 = (t4357 + 0.0010000000474974513_f32);
        t4359 = (t4350 / t4358);
        t4360 = (t4351 / t4358);
        t4361 = (t4348 / t4358);
        t4362 = (t4359 * axis[1]);
        t4363 = (t4360 * axis[0]);
        t4364 = (t4359 * axis[2]);
        t4365 = (t4363 - t4362);
        t4366 = (t4361 * axis[0]);
        t4367 = (t4361 * axis[1]);
        t4368 = (t4364 - t4366);
        t4369 = (t4360 * axis[2]);
        t4370 = (t4367 - t4369);
        t4371 = (t4333 * axis[0]);
        t4372 = (t4334 * axis[1]);
        t4373 = (t4371 + t4372);
        t4374 = (t4335 * axis[2]);
        t4375 = (t4373 + t4374);
        t4376 = (t4368 * t4334);
        t4377 = (t4333 * t4370);
        t4378 = (t4376 + t4377);
        t4379 = (t4365 * t4335);
        t4380 = (t4378 + t4379);
        t4381 = !(t4375 > -3.0_f32);
        if t4381 {
        } else {
            t4382 = !(3.0_f32 > t4375);
            if t4382 {
            } else {
                t4383 = !(0.800000011920929_f32 > t4380);
                if t4383 {
                } else {
                    geometry_contact(
                        v,
                        w,
                        "plane",
                        [origin[0], origin[1], origin[2]],
                        Some([t4359, t4360, t4361]),
                        Response {
                            thickness: 0.20000000298023224_f32,
                            friction: 1.0_f32,
                            bounce: 1.5_f32,
                            correction: 1.0_f32,
                        },
                        0,
                    );
                }
                t4384 = (t4370 * 0.800000011920929_f32);
                t4385 = (t4365 * 0.800000011920929_f32);
                t4386 = (t4384 + origin[0]);
                t4387 = (t4368 * 0.800000011920929_f32);
                t4388 = (origin[1] + t4387);
                t4389 = (origin[2] + t4385);
                geometry_contact(
                    v,
                    w,
                    "line",
                    [t4386, t4388, t4389],
                    Some([axis[0], axis[1], axis[2]]),
                    Response {
                        thickness: 0.20000000298023224_f32,
                        friction: 1.0_f32,
                        bounce: 1.5_f32,
                        correction: 1.0_f32,
                    },
                    0,
                );
            }
        }
        t4390 = !(0.800000011920929_f32 > t4380);
        if t4390 {
        } else {
            t4391 = (axis[1] * 2.5999999046325684_f32);
            t4392 = (axis[0] * 2.5999999046325684_f32);
            t4393 = (axis[2] * 2.5999999046325684_f32);
            t4394 = (t4392 + origin[0]);
            t4395 = (origin[1] + t4391);
            t4396 = (origin[2] + t4393);
            geometry_contact(
                v,
                w,
                "line",
                [t4394, t4395, t4396],
                Some([t4370, t4368, t4365]),
                Response {
                    thickness: 0.20000000298023224_f32,
                    friction: 1.0_f32,
                    bounce: 1.5_f32,
                    correction: 1.0_f32,
                },
                0,
            );
            t4397 = (origin[0] - t4392);
            t4398 = (origin[1] - t4391);
            t4399 = (origin[2] - t4393);
            geometry_contact(
                v,
                w,
                "line",
                [t4397, t4398, t4399],
                Some([t4370, t4368, t4365]),
                Response {
                    thickness: 0.20000000298023224_f32,
                    friction: 1.0_f32,
                    bounce: 1.5_f32,
                    correction: 1.0_f32,
                },
                0,
            );
        }
        t4402 = (axis[0] * 2.5999999046325684_f32);
        t4403 = (axis[2] * 2.5999999046325684_f32);
        t4404 = (t4368 * 0.800000011920929_f32);
        t4405 = (axis[1] * 2.5999999046325684_f32);
        t4406 = (t4370 * 0.800000011920929_f32);
        t4407 = (t4365 * 0.800000011920929_f32);
        t4408 = (origin[0] + t4406);
        t4409 = (origin[1] + t4404);
        t4410 = (origin[2] + t4407);
        t4411 = (t4408 + t4402);
        t4412 = (t4405 + t4409);
        t4413 = (t4403 + t4410);
        geometry_contact(
            v,
            w,
            "point",
            [t4411, t4412, t4413],
            None,
            Response {
                thickness: 0.20000000298023224_f32,
                friction: 1.0_f32,
                bounce: 1.5_f32,
                correction: 1.0_f32,
            },
            0,
        );
        t4414 = (origin[0] + t4406);
        t4415 = (origin[1] + t4404);
        t4416 = (origin[2] + t4407);
        t4417 = (t4414 - t4402);
        t4418 = (t4415 - t4405);
        t4419 = (t4416 - t4403);
        geometry_contact(
            v,
            w,
            "point",
            [t4417, t4418, t4419],
            None,
            Response {
                thickness: 0.20000000298023224_f32,
                friction: 1.0_f32,
                bounce: 1.5_f32,
                correction: 1.0_f32,
            },
            0,
        );
    }
    return;
}
fn kind_30(v: &mut Vehicle, w: &mut World, origin: V3, axis: V3, scratch: &mut V3) {
    let mut t4420: f32 = 0.0;
    let mut t4421: f32 = 0.0;
    let mut t4422: f32 = 0.0;
    let mut t4426: f32 = 0.0;
    let mut t4427: f32 = 0.0;
    let mut t4428: f32 = 0.0;
    let mut t4429: f32 = 0.0;
    let mut t4430: f32 = 0.0;
    let mut t4431: f32 = 0.0;
    let mut t4432: bool = false;
    let mut t4433: f32 = 0.0;
    let mut t4434: f32 = 0.0;
    let mut t4435: f32 = 0.0;
    let mut t4436: f32 = 0.0;
    let mut t4437: f32 = 0.0;
    let mut t4438: f32 = 0.0;
    let mut t4439: f32 = 0.0;
    let mut t4440: f32 = 0.0;
    let mut t4441: f32 = 0.0;
    let mut t4442: f32 = 0.0;
    let mut t4443: f32 = 0.0;
    let mut t4444: f32 = 0.0;
    let mut t4445: f32 = 0.0;
    let mut t4446: f32 = 0.0;
    let mut t4447: f32 = 0.0;
    let mut t4448: f32 = 0.0;
    let mut t4449: f32 = 0.0;
    let mut t4450: f32 = 0.0;
    let mut t4451: f32 = 0.0;
    let mut t4452: f32 = 0.0;
    let mut t4453: f32 = 0.0;
    let mut t4454: f32 = 0.0;
    let mut t4455: f32 = 0.0;
    let mut t4456: f32 = 0.0;
    let mut t4457: f32 = 0.0;
    let mut t4458: f32 = 0.0;
    let mut t4459: f32 = 0.0;
    let mut t4460: f32 = 0.0;
    let mut t4461: f32 = 0.0;
    let mut t4462: f32 = 0.0;
    let mut t4463: f32 = 0.0;
    let mut t4464: f32 = 0.0;
    let mut t4465: f32 = 0.0;
    let mut t4466: f32 = 0.0;
    let mut t4467: f32 = 0.0;
    let mut t4468: f32 = 0.0;
    let mut t4469: f32 = 0.0;
    let mut t4470: f32 = 0.0;
    let mut t4471: f32 = 0.0;
    let mut t4472: f32 = 0.0;
    let mut t4473: bool = false;
    let mut t4486: bool = false;
    let mut t4546: bool = false;
    let mut t4674: bool = false;
    let mut t4802: bool = false;
    let mut t4474: f32 = 0.0;
    let mut t4475: f32 = 0.0;
    let mut t4476: f32 = 0.0;
    let mut t4477: f32 = 0.0;
    let mut t4478: f32 = 0.0;
    let mut t4479: f32 = 0.0;
    let mut t4480: f32 = 0.0;
    let mut t4481: f32 = 0.0;
    let mut t4482: f32 = 0.0;
    let mut t4483: f32 = 0.0;
    let mut t4484: f32 = 0.0;
    let mut t4485: f32 = 0.0;
    let mut t4487: bool = false;
    let mut t4547: bool = false;
    let mut t4675: bool = false;
    let mut t4803: f32 = 0.0;
    let mut t4804: f32 = 0.0;
    let mut t4805: f32 = 0.0;
    let mut t4806: f32 = 0.0;
    let mut t4807: f32 = 0.0;
    let mut t4808: f32 = 0.0;
    let mut t4809: f32 = 0.0;
    let mut t4810: f32 = 0.0;
    let mut t4811: f32 = 0.0;
    let mut t4812: f32 = 0.0;
    let mut t4813: f32 = 0.0;
    let mut t4814: f32 = 0.0;
    let mut t4488: bool = false;
    let mut t4490: bool = false;
    let mut t4498: f32 = 0.0;
    let mut t4499: f32 = 0.0;
    let mut t4500: f32 = 0.0;
    let mut t4501: f32 = 0.0;
    let mut t4502: f32 = 0.0;
    let mut t4503: f32 = 0.0;
    let mut t4504: f32 = 0.0;
    let mut t4505: f32 = 0.0;
    let mut t4506: f32 = 0.0;
    let mut t4507: f32 = 0.0;
    let mut t4508: f32 = 0.0;
    let mut t4509: f32 = 0.0;
    let mut t4510: f32 = 0.0;
    let mut t4511: f32 = 0.0;
    let mut t4512: f32 = 0.0;
    let mut t4513: f32 = 0.0;
    let mut t4514: f32 = 0.0;
    let mut t4515: f32 = 0.0;
    let mut t4516: f32 = 0.0;
    let mut t4517: f32 = 0.0;
    let mut t4518: f32 = 0.0;
    let mut t4519: f32 = 0.0;
    let mut t4520: f32 = 0.0;
    let mut t4521: f32 = 0.0;
    let mut t4522: f32 = 0.0;
    let mut t4523: f32 = 0.0;
    let mut t4524: f32 = 0.0;
    let mut t4525: f32 = 0.0;
    let mut t4526: f32 = 0.0;
    let mut t4527: f32 = 0.0;
    let mut t4528: f32 = 0.0;
    let mut t4529: f32 = 0.0;
    let mut t4530: f32 = 0.0;
    let mut t4531: f32 = 0.0;
    let mut t4532: f32 = 0.0;
    let mut t4533: f32 = 0.0;
    let mut t4534: f32 = 0.0;
    let mut t4535: f32 = 0.0;
    let mut t4536: f32 = 0.0;
    let mut t4537: f32 = 0.0;
    let mut t4538: f32 = 0.0;
    let mut t4539: f32 = 0.0;
    let mut t4540: f32 = 0.0;
    let mut t4541: f32 = 0.0;
    let mut t4542: f32 = 0.0;
    let mut t4543: f32 = 0.0;
    let mut t4544: f32 = 0.0;
    let mut t4545: f32 = 0.0;
    let mut t4548: f32 = 0.0;
    let mut t4549: f32 = 0.0;
    let mut t4550: f32 = 0.0;
    let mut t4551: bool = false;
    let mut t4558: bool = false;
    let mut t4578: f32 = 0.0;
    let mut t4579: f32 = 0.0;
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
    let mut t4601: f32 = 0.0;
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
    let mut t4612: f32 = 0.0;
    let mut t4613: f32 = 0.0;
    let mut t4614: f32 = 0.0;
    let mut t4615: f32 = 0.0;
    let mut t4616: f32 = 0.0;
    let mut t4617: f32 = 0.0;
    let mut t4618: f32 = 0.0;
    let mut t4619: f32 = 0.0;
    let mut t4620: f32 = 0.0;
    let mut t4621: f32 = 0.0;
    let mut t4622: f32 = 0.0;
    let mut t4623: f32 = 0.0;
    let mut t4624: f32 = 0.0;
    let mut t4625: f32 = 0.0;
    let mut t4626: f32 = 0.0;
    let mut t4627: f32 = 0.0;
    let mut t4628: f32 = 0.0;
    let mut t4629: f32 = 0.0;
    let mut t4630: f32 = 0.0;
    let mut t4631: f32 = 0.0;
    let mut t4632: f32 = 0.0;
    let mut t4633: f32 = 0.0;
    let mut t4634: f32 = 0.0;
    let mut t4635: f32 = 0.0;
    let mut t4636: f32 = 0.0;
    let mut t4637: f32 = 0.0;
    let mut t4638: f32 = 0.0;
    let mut t4639: f32 = 0.0;
    let mut t4640: f32 = 0.0;
    let mut t4641: f32 = 0.0;
    let mut t4642: f32 = 0.0;
    let mut t4643: f32 = 0.0;
    let mut t4644: f32 = 0.0;
    let mut t4645: f32 = 0.0;
    let mut t4646: f32 = 0.0;
    let mut t4647: f32 = 0.0;
    let mut t4648: f32 = 0.0;
    let mut t4649: f32 = 0.0;
    let mut t4650: f32 = 0.0;
    let mut t4651: f32 = 0.0;
    let mut t4652: f32 = 0.0;
    let mut t4653: f32 = 0.0;
    let mut t4654: f32 = 0.0;
    let mut t4655: f32 = 0.0;
    let mut t4656: f32 = 0.0;
    let mut t4657: f32 = 0.0;
    let mut t4658: f32 = 0.0;
    let mut t4659: f32 = 0.0;
    let mut t4660: f32 = 0.0;
    let mut t4661: f32 = 0.0;
    let mut t4662: f32 = 0.0;
    let mut t4663: f32 = 0.0;
    let mut t4664: f32 = 0.0;
    let mut t4665: f32 = 0.0;
    let mut t4666: f32 = 0.0;
    let mut t4667: f32 = 0.0;
    let mut t4668: f32 = 0.0;
    let mut t4669: f32 = 0.0;
    let mut t4670: f32 = 0.0;
    let mut t4671: f32 = 0.0;
    let mut t4672: f32 = 0.0;
    let mut t4673: f32 = 0.0;
    let mut t4676: f32 = 0.0;
    let mut t4677: f32 = 0.0;
    let mut t4678: f32 = 0.0;
    let mut t4679: bool = false;
    let mut t4682: f64 = 0.0;
    let mut t4684: bool = false;
    let mut t4706: f32 = 0.0;
    let mut t4707: f32 = 0.0;
    let mut t4708: f32 = 0.0;
    let mut t4709: f32 = 0.0;
    let mut t4710: f32 = 0.0;
    let mut t4711: f32 = 0.0;
    let mut t4712: f32 = 0.0;
    let mut t4713: f32 = 0.0;
    let mut t4714: f32 = 0.0;
    let mut t4715: f32 = 0.0;
    let mut t4716: f32 = 0.0;
    let mut t4717: f32 = 0.0;
    let mut t4718: f32 = 0.0;
    let mut t4719: f32 = 0.0;
    let mut t4720: f32 = 0.0;
    let mut t4721: f32 = 0.0;
    let mut t4722: f32 = 0.0;
    let mut t4723: f32 = 0.0;
    let mut t4724: f32 = 0.0;
    let mut t4725: f32 = 0.0;
    let mut t4726: f32 = 0.0;
    let mut t4727: f32 = 0.0;
    let mut t4728: f32 = 0.0;
    let mut t4729: f32 = 0.0;
    let mut t4730: f32 = 0.0;
    let mut t4731: f32 = 0.0;
    let mut t4732: f32 = 0.0;
    let mut t4733: f32 = 0.0;
    let mut t4734: f32 = 0.0;
    let mut t4735: f32 = 0.0;
    let mut t4736: f32 = 0.0;
    let mut t4737: f32 = 0.0;
    let mut t4738: f32 = 0.0;
    let mut t4739: f32 = 0.0;
    let mut t4740: f32 = 0.0;
    let mut t4741: f32 = 0.0;
    let mut t4742: f32 = 0.0;
    let mut t4743: f32 = 0.0;
    let mut t4744: f32 = 0.0;
    let mut t4745: f32 = 0.0;
    let mut t4746: f32 = 0.0;
    let mut t4747: f32 = 0.0;
    let mut t4748: f32 = 0.0;
    let mut t4749: f32 = 0.0;
    let mut t4750: f32 = 0.0;
    let mut t4751: f32 = 0.0;
    let mut t4752: f32 = 0.0;
    let mut t4753: f32 = 0.0;
    let mut t4754: f32 = 0.0;
    let mut t4755: f32 = 0.0;
    let mut t4756: f32 = 0.0;
    let mut t4757: f32 = 0.0;
    let mut t4758: f32 = 0.0;
    let mut t4759: f32 = 0.0;
    let mut t4760: f32 = 0.0;
    let mut t4761: f32 = 0.0;
    let mut t4762: f32 = 0.0;
    let mut t4763: f32 = 0.0;
    let mut t4764: f32 = 0.0;
    let mut t4765: f32 = 0.0;
    let mut t4766: f32 = 0.0;
    let mut t4767: f32 = 0.0;
    let mut t4768: f32 = 0.0;
    let mut t4769: f32 = 0.0;
    let mut t4770: f32 = 0.0;
    let mut t4771: f32 = 0.0;
    let mut t4772: f32 = 0.0;
    let mut t4773: f32 = 0.0;
    let mut t4774: f32 = 0.0;
    let mut t4775: f32 = 0.0;
    let mut t4776: f32 = 0.0;
    let mut t4777: f32 = 0.0;
    let mut t4778: f32 = 0.0;
    let mut t4779: f32 = 0.0;
    let mut t4780: f32 = 0.0;
    let mut t4781: f32 = 0.0;
    let mut t4782: f32 = 0.0;
    let mut t4783: f32 = 0.0;
    let mut t4784: f32 = 0.0;
    let mut t4785: f32 = 0.0;
    let mut t4786: f32 = 0.0;
    let mut t4787: f32 = 0.0;
    let mut t4788: f32 = 0.0;
    let mut t4789: f32 = 0.0;
    let mut t4790: f32 = 0.0;
    let mut t4791: f32 = 0.0;
    let mut t4792: f32 = 0.0;
    let mut t4793: f32 = 0.0;
    let mut t4794: f32 = 0.0;
    let mut t4795: f32 = 0.0;
    let mut t4796: f32 = 0.0;
    let mut t4797: f32 = 0.0;
    let mut t4798: f32 = 0.0;
    let mut t4799: f32 = 0.0;
    let mut t4800: f32 = 0.0;
    let mut t4801: f32 = 0.0;
    let mut t4489: bool = false;
    let mut t4491: bool = false;
    let mut t4552: f64 = 0.0;
    let mut t4554: f64 = 0.0;
    let mut t4556: f64 = 0.0;
    let mut t4557: bool = false;
    let mut t4559: bool = false;
    let mut t4680: f32 = 0.0;
    let mut t4681: bool = false;
    let mut t4685: f64 = 0.0;
    let mut t4687: bool = false;
    let mut t4492: f32 = 0.0;
    let mut t4493: f32 = 0.0;
    let mut t4494: f32 = 0.0;
    let mut t4495: f32 = 0.0;
    let mut t4496: f32 = 0.0;
    let mut t4497: f32 = 0.0;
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
    let mut t4688: f32 = 0.0;
    let mut t4689: f32 = 0.0;
    let mut t4690: f32 = 0.0;
    let mut t4691: f32 = 0.0;
    let mut t4692: f32 = 0.0;
    let mut t4693: f32 = 0.0;
    let mut t4694: f32 = 0.0;
    let mut t4695: f32 = 0.0;
    let mut t4696: f32 = 0.0;
    let mut t4697: f32 = 0.0;
    let mut t4698: f32 = 0.0;
    let mut t4699: f32 = 0.0;
    let mut t4700: f32 = 0.0;
    let mut t4701: f32 = 0.0;
    let mut t4702: f32 = 0.0;
    let mut t4703: f32 = 0.0;
    let mut t4704: f32 = 0.0;
    let mut t4705: f32 = 0.0;
    t4420 = (v.state.vec(0x58)[0] - origin[0]);
    t4421 = (v.state.vec(0x58)[1] - origin[1]);
    t4422 = (v.state.vec(0x58)[2] - origin[2]);
    t4426 = (t4420 * t4420);
    t4427 = (t4422 * t4422);
    t4428 = (t4426 + t4427);
    t4429 = v.param(24);
    t4430 = (t4429 + 20.5_f32);
    t4431 = (t4430 * t4430);
    t4432 = !(t4431 > t4428);
    if t4432 {
    } else {
        scratch[0] = axis[0];
        scratch[1] = axis[1];
        scratch[2] = axis[2];
        t4433 = (axis[1] * 0.0_f32);
        t4434 = (axis[0] * 0.0_f32);
        t4435 = (axis[2] * 0.0_f32);
        t4436 = (axis[2] - t4433);
        t4437 = (t4433 - axis[0]);
        t4438 = (t4434 - t4435);
        t4439 = (t4436 * t4436);
        t4440 = (t4438 * t4438);
        t4441 = (t4440 + t4439);
        t4442 = (t4437 * t4437);
        t4443 = (t4441 + t4442);
        t4444 = sqrt(t4443);
        t4445 = (t4444 + 0.0010000000474974513_f32);
        t4446 = (t4436 / t4445);
        t4447 = (t4438 / t4445);
        t4448 = (t4437 / t4445);
        t4449 = (t4446 * axis[1]);
        t4450 = (t4446 * axis[2]);
        t4451 = (t4448 * axis[1]);
        t4452 = (t4447 * axis[0]);
        t4453 = (t4452 - t4449);
        t4454 = (t4448 * axis[0]);
        t4455 = (t4450 - t4454);
        t4456 = (t4447 * axis[2]);
        t4457 = (t4451 - t4456);
        t4458 = (t4420 * axis[0]);
        t4459 = (t4421 * axis[1]);
        t4460 = (t4458 + t4459);
        t4461 = (t4422 * axis[2]);
        t4462 = (t4460 + t4461);
        t4463 = (t4421 * t4455);
        t4464 = (t4420 * t4457);
        t4465 = (t4420 * t4446);
        t4466 = (t4463 + t4464);
        t4467 = (t4421 * t4447);
        t4468 = (t4422 * t4453);
        t4469 = (t4467 + t4465);
        t4470 = (t4422 * t4448);
        t4471 = (t4466 + t4468);
        t4472 = (t4469 + t4470);
        t4473 = !(8.5_f32 > t4471);
        if t4473 {
        } else {
            t4474 = (axis[0] * 10.0_f32);
            t4475 = (axis[1] * 10.0_f32);
            t4476 = (axis[2] * 10.0_f32);
            t4477 = (origin[0] - t4474);
            t4478 = (origin[1] - t4475);
            t4479 = (origin[2] - t4476);
            geometry_contact(
                v,
                w,
                "line",
                [t4477, t4478, t4479],
                Some([t4457, t4455, t4453]),
                Response {
                    thickness: 0.4000000059604645_f32,
                    friction: 1.0_f32,
                    bounce: 1.2000000476837158_f32,
                    correction: 1.0_f32,
                },
                0,
            );
            t4480 = (axis[0] * 10.0_f32);
            t4481 = (axis[1] * 10.0_f32);
            t4482 = (axis[2] * 10.0_f32);
            t4483 = (t4480 + origin[0]);
            t4484 = (t4481 + origin[1]);
            t4485 = (t4482 + origin[2]);
            geometry_contact(
                v,
                w,
                "line",
                [t4483, t4484, t4485],
                Some([t4457, t4455, t4453]),
                Response {
                    thickness: 0.4000000059604645_f32,
                    friction: 1.0_f32,
                    bounce: 1.2000000476837158_f32,
                    correction: 1.0_f32,
                },
                0,
            );
        }
        t4486 = !(10.0_f32 > t4462);
        if t4486 {
        } else {
            t4487 = !(t4462 > -10.0_f32);
            if t4487 {
            } else {
                t4488 = !(8.300000190734863_f32 > t4471);
                if t4488 {
                } else {
                    t4489 = !(t4471 > 5.699999809265137_f32);
                    if t4489 {
                    } else {
                        geometry_contact(
                            v,
                            w,
                            "plane",
                            [origin[0], origin[1], origin[2]],
                            Some([t4446, t4447, t4448]),
                            Response {
                                thickness: 0.5_f32,
                                friction: 1.0_f32,
                                bounce: 1.2000000476837158_f32,
                                correction: 1.0_f32,
                            },
                            0,
                        );
                    }
                }
                t4490 = !(0.30000001192092896_f32 > t4472);
                if t4490 {
                } else {
                    t4491 = !(t4472 > -0.30000001192092896_f32);
                    if t4491 {
                    } else {
                        t4492 = (t4457 * 7.0_f32);
                        t4493 = (t4455 * 7.0_f32);
                        t4494 = (t4453 * 7.0_f32);
                        t4495 = (t4492 + origin[0]);
                        t4496 = (t4493 + origin[1]);
                        t4497 = (t4494 + origin[2]);
                        geometry_contact(
                            v,
                            w,
                            "plane",
                            [t4495, t4496, t4497],
                            Some([t4457, t4455, t4453]),
                            Response {
                                thickness: 1.5_f32,
                                friction: 1.0_f32,
                                bounce: 1.2000000476837158_f32,
                                correction: 1.0_f32,
                            },
                            0,
                        );
                    }
                }
                t4498 = (t4446 * 0.30000001192092896_f32);
                t4499 = (t4447 * 0.30000001192092896_f32);
                t4500 = (t4448 * 0.30000001192092896_f32);
                t4501 = (t4457 * 5.699999809265137_f32);
                t4502 = (t4455 * 5.699999809265137_f32);
                t4503 = (t4453 * 5.699999809265137_f32);
                t4504 = (t4501 + origin[0]);
                t4505 = (t4502 + origin[1]);
                t4506 = (t4503 + origin[2]);
                t4507 = (t4498 + t4504);
                t4508 = (t4499 + t4505);
                t4509 = (t4500 + t4506);
                geometry_contact(
                    v,
                    w,
                    "line",
                    [t4507, t4508, t4509],
                    Some([axis[0], axis[1], axis[2]]),
                    Response {
                        thickness: 0.20000000298023224_f32,
                        friction: 1.0_f32,
                        bounce: 1.2000000476837158_f32,
                        correction: 1.0_f32,
                    },
                    0,
                );
                t4510 = (t4446 * 0.30000001192092896_f32);
                t4511 = (t4447 * 0.30000001192092896_f32);
                t4512 = (t4448 * 0.30000001192092896_f32);
                t4513 = (t4457 * 8.300000190734863_f32);
                t4514 = (t4455 * 8.300000190734863_f32);
                t4515 = (t4453 * 8.300000190734863_f32);
                t4516 = (t4513 + origin[0]);
                t4517 = (t4514 + origin[1]);
                t4518 = (t4515 + origin[2]);
                t4519 = (t4510 + t4516);
                t4520 = (t4511 + t4517);
                t4521 = (t4512 + t4518);
                geometry_contact(
                    v,
                    w,
                    "line",
                    [t4519, t4520, t4521],
                    Some([axis[0], axis[1], axis[2]]),
                    Response {
                        thickness: 0.20000000298023224_f32,
                        friction: 1.0_f32,
                        bounce: 1.2000000476837158_f32,
                        correction: 1.0_f32,
                    },
                    0,
                );
                t4522 = (t4446 * 0.30000001192092896_f32);
                t4523 = (t4447 * 0.30000001192092896_f32);
                t4524 = (t4448 * 0.30000001192092896_f32);
                t4525 = (t4457 * 5.699999809265137_f32);
                t4526 = (t4455 * 5.699999809265137_f32);
                t4527 = (t4453 * 5.699999809265137_f32);
                t4528 = (t4525 + origin[0]);
                t4529 = (t4526 + origin[1]);
                t4530 = (t4527 + origin[2]);
                t4531 = (t4528 - t4522);
                t4532 = (t4529 - t4523);
                t4533 = (t4530 - t4524);
                geometry_contact(
                    v,
                    w,
                    "line",
                    [t4531, t4532, t4533],
                    Some([axis[0], axis[1], axis[2]]),
                    Response {
                        thickness: 0.20000000298023224_f32,
                        friction: 1.0_f32,
                        bounce: 1.2000000476837158_f32,
                        correction: 1.0_f32,
                    },
                    0,
                );
                t4534 = (t4446 * 0.30000001192092896_f32);
                t4535 = (t4447 * 0.30000001192092896_f32);
                t4536 = (t4448 * 0.30000001192092896_f32);
                t4537 = (t4457 * 8.300000190734863_f32);
                t4538 = (t4455 * 8.300000190734863_f32);
                t4539 = (t4453 * 8.300000190734863_f32);
                t4540 = (t4537 + origin[0]);
                t4541 = (t4538 + origin[1]);
                t4542 = (t4539 + origin[2]);
                t4543 = (t4540 - t4534);
                t4544 = (t4541 - t4535);
                t4545 = (t4542 - t4536);
                geometry_contact(
                    v,
                    w,
                    "line",
                    [t4543, t4544, t4545],
                    Some([axis[0], axis[1], axis[2]]),
                    Response {
                        thickness: 0.20000000298023224_f32,
                        friction: 1.0_f32,
                        bounce: 1.2000000476837158_f32,
                        correction: 1.0_f32,
                    },
                    0,
                );
            }
        }
        t4546 = !(-10.0_f32 > t4462);
        if t4546 {
        } else {
            t4547 = !(t4462 > -20.0_f32);
            if t4547 {
            } else {
                t4548 = (t4462 + 20.0_f32);
                t4549 = (t4548 * 0.550000011920929_f32);
                t4550 = (t4549 + 2.799999952316284_f32);
                t4551 = !(t4550 > t4471);
                if t4551 {
                } else {
                    t4552 = f64::from(t4549);
                    t4554 = f64::from(t4471);
                    t4556 = (t4552 + 0.2);
                    t4557 = !(t4554 > t4556);
                    if t4557 {
                    } else {
                        geometry_contact(
                            v,
                            w,
                            "plane",
                            [origin[0], origin[1], origin[2]],
                            Some([t4446, t4447, t4448]),
                            Response {
                                thickness: 0.5_f32,
                                friction: 1.0_f32,
                                bounce: 1.2000000476837158_f32,
                                correction: 1.0_f32,
                            },
                            0,
                        );
                    }
                }
                t4558 = !(0.30000001192092896_f32 > t4472);
                if t4558 {
                } else {
                    t4559 = !(t4472 > -0.30000001192092896_f32);
                    if t4559 {
                    } else {
                        t4560 = (axis[0] * 0.550000011920929_f32);
                        t4561 = (axis[1] * 0.550000011920929_f32);
                        t4562 = (axis[2] * 0.550000011920929_f32);
                        t4563 = (t4457 - t4560);
                        t4564 = (t4455 - t4561);
                        t4565 = (t4453 - t4562);
                        t4566 = (t4457 * 2.75_f32);
                        t4567 = (t4455 * 2.75_f32);
                        t4568 = (t4453 * 2.75_f32);
                        t4569 = (axis[0] * 20.0_f32);
                        t4570 = (axis[1] * 20.0_f32);
                        t4571 = (axis[2] * 20.0_f32);
                        t4572 = (origin[0] - t4569);
                        t4573 = (origin[1] - t4570);
                        t4574 = (origin[2] - t4571);
                        t4575 = (t4566 + t4572);
                        t4576 = (t4567 + t4573);
                        t4577 = (t4568 + t4574);
                        geometry_contact(
                            v,
                            w,
                            "plane",
                            [t4575, t4576, t4577],
                            Some([t4563, t4564, t4565]),
                            Response {
                                thickness: 1.3140000104904175_f32,
                                friction: 1.0_f32,
                                bounce: 1.2000000476837158_f32,
                                correction: 1.0_f32,
                            },
                            0,
                        );
                    }
                }
                t4578 = (t4457 * 0.550000011920929_f32);
                t4579 = (t4455 * 0.550000011920929_f32);
                t4580 = (t4453 * 0.550000011920929_f32);
                t4581 = (t4578 + axis[0]);
                t4582 = (t4579 + axis[1]);
                t4583 = (t4580 + axis[2]);
                t4584 = (t4457 * 2.799999952316284_f32);
                t4585 = (t4455 * 2.799999952316284_f32);
                t4586 = (t4453 * 2.799999952316284_f32);
                t4587 = (t4446 * 0.30000001192092896_f32);
                t4588 = (t4447 * 0.30000001192092896_f32);
                t4589 = (t4448 * 0.30000001192092896_f32);
                t4590 = (axis[0] * 20.0_f32);
                t4591 = (axis[1] * 20.0_f32);
                t4592 = (axis[2] * 20.0_f32);
                t4593 = (origin[0] - t4590);
                t4594 = (origin[1] - t4591);
                t4595 = (origin[2] - t4592);
                t4596 = (t4587 + t4593);
                t4597 = (t4588 + t4594);
                t4598 = (t4589 + t4595);
                t4599 = (t4584 + t4596);
                t4600 = (t4585 + t4597);
                t4601 = (t4586 + t4598);
                geometry_contact(
                    v,
                    w,
                    "line",
                    [t4599, t4600, t4601],
                    Some([t4581, t4582, t4583]),
                    Response {
                        thickness: 0.20000000298023224_f32,
                        friction: 1.0_f32,
                        bounce: 1.2000000476837158_f32,
                        correction: 1.0_f32,
                    },
                    0,
                );
                t4602 = (t4457 * 0.550000011920929_f32);
                t4603 = (t4455 * 0.550000011920929_f32);
                t4604 = (t4453 * 0.550000011920929_f32);
                t4605 = (t4602 + axis[0]);
                t4606 = (t4603 + axis[1]);
                t4607 = (t4604 + axis[2]);
                t4608 = (t4457 * 2.799999952316284_f32);
                t4609 = (t4455 * 2.799999952316284_f32);
                t4610 = (t4453 * 2.799999952316284_f32);
                t4611 = (t4446 * 0.30000001192092896_f32);
                t4612 = (t4447 * 0.30000001192092896_f32);
                t4613 = (t4448 * 0.30000001192092896_f32);
                t4614 = (axis[0] * 20.0_f32);
                t4615 = (axis[1] * 20.0_f32);
                t4616 = (axis[2] * 20.0_f32);
                t4617 = (origin[0] - t4614);
                t4618 = (origin[1] - t4615);
                t4619 = (origin[2] - t4616);
                t4620 = (t4617 - t4611);
                t4621 = (t4618 - t4612);
                t4622 = (t4619 - t4613);
                t4623 = (t4608 + t4620);
                t4624 = (t4609 + t4621);
                t4625 = (t4610 + t4622);
                geometry_contact(
                    v,
                    w,
                    "line",
                    [t4623, t4624, t4625],
                    Some([t4605, t4606, t4607]),
                    Response {
                        thickness: 0.20000000298023224_f32,
                        friction: 1.0_f32,
                        bounce: 1.2000000476837158_f32,
                        correction: 1.0_f32,
                    },
                    0,
                );
                t4626 = (t4457 * 0.550000011920929_f32);
                t4627 = (t4455 * 0.550000011920929_f32);
                t4628 = (t4453 * 0.550000011920929_f32);
                t4629 = (t4626 + axis[0]);
                t4630 = (t4627 + axis[1]);
                t4631 = (t4628 + axis[2]);
                t4632 = (t4457 * 0.20000000298023224_f32);
                t4633 = (t4455 * 0.20000000298023224_f32);
                t4634 = (t4453 * 0.20000000298023224_f32);
                t4635 = (t4446 * 0.30000001192092896_f32);
                t4636 = (t4447 * 0.30000001192092896_f32);
                t4637 = (t4448 * 0.30000001192092896_f32);
                t4638 = (axis[0] * 20.0_f32);
                t4639 = (axis[1] * 20.0_f32);
                t4640 = (axis[2] * 20.0_f32);
                t4641 = (origin[0] - t4638);
                t4642 = (origin[1] - t4639);
                t4643 = (origin[2] - t4640);
                t4644 = (t4635 + t4641);
                t4645 = (t4636 + t4642);
                t4646 = (t4637 + t4643);
                t4647 = (t4632 + t4644);
                t4648 = (t4633 + t4645);
                t4649 = (t4634 + t4646);
                geometry_contact(
                    v,
                    w,
                    "line",
                    [t4647, t4648, t4649],
                    Some([t4629, t4630, t4631]),
                    Response {
                        thickness: 0.20000000298023224_f32,
                        friction: 1.0_f32,
                        bounce: 1.2000000476837158_f32,
                        correction: 1.0_f32,
                    },
                    0,
                );
                t4650 = (t4457 * 0.550000011920929_f32);
                t4651 = (t4455 * 0.550000011920929_f32);
                t4652 = (t4453 * 0.550000011920929_f32);
                t4653 = (t4650 + axis[0]);
                t4654 = (t4651 + axis[1]);
                t4655 = (t4652 + axis[2]);
                t4656 = (t4457 * 0.20000000298023224_f32);
                t4657 = (t4455 * 0.20000000298023224_f32);
                t4658 = (t4453 * 0.20000000298023224_f32);
                t4659 = (t4446 * 0.30000001192092896_f32);
                t4660 = (t4447 * 0.30000001192092896_f32);
                t4661 = (t4448 * 0.30000001192092896_f32);
                t4662 = (axis[0] * 20.0_f32);
                t4663 = (axis[1] * 20.0_f32);
                t4664 = (axis[2] * 20.0_f32);
                t4665 = (origin[0] - t4662);
                t4666 = (origin[1] - t4663);
                t4667 = (origin[2] - t4664);
                t4668 = (t4665 - t4659);
                t4669 = (t4666 - t4660);
                t4670 = (t4667 - t4661);
                t4671 = (t4656 + t4668);
                t4672 = (t4657 + t4669);
                t4673 = (t4658 + t4670);
                geometry_contact(
                    v,
                    w,
                    "line",
                    [t4671, t4672, t4673],
                    Some([t4653, t4654, t4655]),
                    Response {
                        thickness: 0.20000000298023224_f32,
                        friction: 1.0_f32,
                        bounce: 1.2000000476837158_f32,
                        correction: 1.0_f32,
                    },
                    0,
                );
            }
        }
        t4674 = !(20.0_f32 > t4462);
        if t4674 {
        } else {
            t4675 = !(t4462 > 10.0_f32);
            if t4675 {
            } else {
                t4676 = (20.0_f32 - t4462);
                t4677 = (t4676 * 0.550000011920929_f32);
                t4678 = (t4677 + 2.799999952316284_f32);
                t4679 = !(t4678 > t4471);
                if t4679 {
                } else {
                    t4680 = (t4677 + 0.20000000298023224_f32);
                    t4681 = !(t4471 > t4680);
                    if t4681 {
                    } else {
                        geometry_contact(
                            v,
                            w,
                            "plane",
                            [origin[0], origin[1], origin[2]],
                            Some([t4446, t4447, t4448]),
                            Response {
                                thickness: 0.5_f32,
                                friction: 1.0_f32,
                                bounce: 1.2000000476837158_f32,
                                correction: 1.0_f32,
                            },
                            0,
                        );
                    }
                }
                t4682 = f64::from(t4472);
                t4684 = !(0.3 > t4682);
                if t4684 {
                } else {
                    t4685 = f64::from(t4472);
                    t4687 = !(t4685 > -(0.3));
                    if t4687 {
                    } else {
                        t4688 = (axis[0] * 0.550000011920929_f32);
                        t4689 = (axis[1] * 0.550000011920929_f32);
                        t4690 = (axis[2] * 0.550000011920929_f32);
                        t4691 = (t4688 + t4457);
                        t4692 = (t4689 + t4455);
                        t4693 = (t4690 + t4453);
                        t4694 = (t4457 * 2.75_f32);
                        t4695 = (t4455 * 2.75_f32);
                        t4696 = (t4453 * 2.75_f32);
                        t4697 = (axis[0] * 20.0_f32);
                        t4698 = (axis[1] * 20.0_f32);
                        t4699 = (axis[2] * 20.0_f32);
                        t4700 = (t4697 + origin[0]);
                        t4701 = (t4698 + origin[1]);
                        t4702 = (t4699 + origin[2]);
                        t4703 = (t4694 + t4700);
                        t4704 = (t4695 + t4701);
                        t4705 = (t4696 + t4702);
                        geometry_contact(
                            v,
                            w,
                            "plane",
                            [t4703, t4704, t4705],
                            Some([t4691, t4692, t4693]),
                            Response {
                                thickness: 1.3140000104904175_f32,
                                friction: 1.0_f32,
                                bounce: 1.2000000476837158_f32,
                                correction: 1.0_f32,
                            },
                            0,
                        );
                    }
                }
                t4706 = (t4457 * 0.550000011920929_f32);
                t4707 = (t4455 * 0.550000011920929_f32);
                t4708 = (t4453 * 0.550000011920929_f32);
                t4709 = (axis[0] - t4706);
                t4710 = (axis[1] - t4707);
                t4711 = (axis[2] - t4708);
                t4712 = (t4457 * 2.799999952316284_f32);
                t4713 = (t4455 * 2.799999952316284_f32);
                t4714 = (t4453 * 2.799999952316284_f32);
                t4715 = (t4446 * 0.30000001192092896_f32);
                t4716 = (t4447 * 0.30000001192092896_f32);
                t4717 = (t4448 * 0.30000001192092896_f32);
                t4718 = (axis[0] * 20.0_f32);
                t4719 = (axis[1] * 20.0_f32);
                t4720 = (axis[2] * 20.0_f32);
                t4721 = (t4718 + origin[0]);
                t4722 = (t4719 + origin[1]);
                t4723 = (t4720 + origin[2]);
                t4724 = (t4715 + t4721);
                t4725 = (t4716 + t4722);
                t4726 = (t4717 + t4723);
                t4727 = (t4712 + t4724);
                t4728 = (t4713 + t4725);
                t4729 = (t4714 + t4726);
                geometry_contact(
                    v,
                    w,
                    "line",
                    [t4727, t4728, t4729],
                    Some([t4709, t4710, t4711]),
                    Response {
                        thickness: 0.20000000298023224_f32,
                        friction: 1.0_f32,
                        bounce: 1.2000000476837158_f32,
                        correction: 1.0_f32,
                    },
                    0,
                );
                t4730 = (t4457 * 0.550000011920929_f32);
                t4731 = (t4455 * 0.550000011920929_f32);
                t4732 = (t4453 * 0.550000011920929_f32);
                t4733 = (axis[0] - t4730);
                t4734 = (axis[1] - t4731);
                t4735 = (axis[2] - t4732);
                t4736 = (t4457 * 2.799999952316284_f32);
                t4737 = (t4455 * 2.799999952316284_f32);
                t4738 = (t4453 * 2.799999952316284_f32);
                t4739 = (t4446 * 0.30000001192092896_f32);
                t4740 = (t4447 * 0.30000001192092896_f32);
                t4741 = (t4448 * 0.30000001192092896_f32);
                t4742 = (axis[0] * 20.0_f32);
                t4743 = (axis[1] * 20.0_f32);
                t4744 = (axis[2] * 20.0_f32);
                t4745 = (t4742 + origin[0]);
                t4746 = (t4743 + origin[1]);
                t4747 = (t4744 + origin[2]);
                t4748 = (t4745 - t4739);
                t4749 = (t4746 - t4740);
                t4750 = (t4747 - t4741);
                t4751 = (t4736 + t4748);
                t4752 = (t4737 + t4749);
                t4753 = (t4738 + t4750);
                geometry_contact(
                    v,
                    w,
                    "line",
                    [t4751, t4752, t4753],
                    Some([t4733, t4734, t4735]),
                    Response {
                        thickness: 0.20000000298023224_f32,
                        friction: 1.0_f32,
                        bounce: 1.2000000476837158_f32,
                        correction: 1.0_f32,
                    },
                    0,
                );
                t4754 = (t4457 * 0.550000011920929_f32);
                t4755 = (t4455 * 0.550000011920929_f32);
                t4756 = (t4453 * 0.550000011920929_f32);
                t4757 = (t4754 + axis[0]);
                t4758 = (t4755 + axis[1]);
                t4759 = (t4756 + axis[2]);
                t4760 = (t4457 * 0.20000000298023224_f32);
                t4761 = (t4455 * 0.20000000298023224_f32);
                t4762 = (t4453 * 0.20000000298023224_f32);
                t4763 = (t4446 * 0.30000001192092896_f32);
                t4764 = (t4447 * 0.30000001192092896_f32);
                t4765 = (t4448 * 0.30000001192092896_f32);
                t4766 = (axis[0] * 20.0_f32);
                t4767 = (axis[1] * 20.0_f32);
                t4768 = (axis[2] * 20.0_f32);
                t4769 = (origin[0] - t4766);
                t4770 = (origin[1] - t4767);
                t4771 = (origin[2] - t4768);
                t4772 = (t4763 + t4769);
                t4773 = (t4764 + t4770);
                t4774 = (t4765 + t4771);
                t4775 = (t4760 + t4772);
                t4776 = (t4761 + t4773);
                t4777 = (t4762 + t4774);
                geometry_contact(
                    v,
                    w,
                    "line",
                    [t4775, t4776, t4777],
                    Some([t4757, t4758, t4759]),
                    Response {
                        thickness: 0.20000000298023224_f32,
                        friction: 1.0_f32,
                        bounce: 1.2000000476837158_f32,
                        correction: 1.0_f32,
                    },
                    0,
                );
                t4778 = (t4457 * 0.550000011920929_f32);
                t4779 = (t4455 * 0.550000011920929_f32);
                t4780 = (t4453 * 0.550000011920929_f32);
                t4781 = (t4778 + axis[0]);
                t4782 = (t4779 + axis[1]);
                t4783 = (t4780 + axis[2]);
                t4784 = (t4457 * 0.20000000298023224_f32);
                t4785 = (t4455 * 0.20000000298023224_f32);
                t4786 = (t4453 * 0.20000000298023224_f32);
                t4787 = (t4446 * 0.30000001192092896_f32);
                t4788 = (t4447 * 0.30000001192092896_f32);
                t4789 = (t4448 * 0.30000001192092896_f32);
                t4790 = (axis[0] * 20.0_f32);
                t4791 = (axis[1] * 20.0_f32);
                t4792 = (axis[2] * 20.0_f32);
                t4793 = (origin[0] - t4790);
                t4794 = (origin[1] - t4791);
                t4795 = (origin[2] - t4792);
                t4796 = (t4793 - t4787);
                t4797 = (t4794 - t4788);
                t4798 = (t4795 - t4789);
                t4799 = (t4784 + t4796);
                t4800 = (t4785 + t4797);
                t4801 = (t4786 + t4798);
                geometry_contact(
                    v,
                    w,
                    "line",
                    [t4799, t4800, t4801],
                    Some([t4781, t4782, t4783]),
                    Response {
                        thickness: 0.20000000298023224_f32,
                        friction: 1.0_f32,
                        bounce: 1.2000000476837158_f32,
                        correction: 1.0_f32,
                    },
                    0,
                );
            }
        }
        t4802 = !(3.0_f32 > t4471);
        if t4802 {
        } else {
            t4803 = (axis[0] * 20.0_f32);
            t4804 = (axis[1] * 20.0_f32);
            t4805 = (axis[2] * 20.0_f32);
            t4806 = (origin[0] - t4803);
            t4807 = (origin[1] - t4804);
            t4808 = (origin[2] - t4805);
            geometry_contact(
                v,
                w,
                "line",
                [t4806, t4807, t4808],
                Some([t4457, t4455, t4453]),
                Response {
                    thickness: 0.5_f32,
                    friction: 1.0_f32,
                    bounce: 1.2000000476837158_f32,
                    correction: 1.0_f32,
                },
                0,
            );
            t4809 = (axis[0] * 20.0_f32);
            t4810 = (axis[1] * 20.0_f32);
            t4811 = (axis[2] * 20.0_f32);
            t4812 = (t4809 + origin[0]);
            t4813 = (t4810 + origin[1]);
            t4814 = (t4811 + origin[2]);
            geometry_contact(
                v,
                w,
                "line",
                [t4812, t4813, t4814],
                Some([t4457, t4455, t4453]),
                Response {
                    thickness: 0.5_f32,
                    friction: 1.0_f32,
                    bounce: 1.2000000476837158_f32,
                    correction: 1.0_f32,
                },
                0,
            );
        }
    }
    return;
}
fn kind_31(v: &mut Vehicle, w: &mut World, origin: V3, axis: V3, scratch: &mut V3) {
    let mut t4815: f32 = 0.0;
    let mut t4816: f32 = 0.0;
    let mut t4817: f32 = 0.0;
    let mut t4821: f32 = 0.0;
    let mut t4822: f32 = 0.0;
    let mut t4823: f32 = 0.0;
    let mut t4824: f32 = 0.0;
    let mut t4825: f32 = 0.0;
    let mut t4826: f32 = 0.0;
    let mut t4827: bool = false;
    let mut t4828: f32 = 0.0;
    let mut t4829: f32 = 0.0;
    let mut t4830: f32 = 0.0;
    let mut t4831: f32 = 0.0;
    let mut t4832: f32 = 0.0;
    let mut t4833: f32 = 0.0;
    let mut t4834: f32 = 0.0;
    let mut t4835: f32 = 0.0;
    let mut t4836: f32 = 0.0;
    let mut t4837: f32 = 0.0;
    let mut t4838: f32 = 0.0;
    let mut t4839: f32 = 0.0;
    let mut t4840: f32 = 0.0;
    let mut t4841: f32 = 0.0;
    let mut t4842: f32 = 0.0;
    let mut t4843: f32 = 0.0;
    let mut t4844: f32 = 0.0;
    let mut t4845: f32 = 0.0;
    let mut t4846: f32 = 0.0;
    let mut t4847: f32 = 0.0;
    let mut t4848: f32 = 0.0;
    let mut t4849: f32 = 0.0;
    let mut t4850: f32 = 0.0;
    let mut t4851: f32 = 0.0;
    let mut t4852: f32 = 0.0;
    let mut t4853: f32 = 0.0;
    let mut t4854: f32 = 0.0;
    let mut t4855: f32 = 0.0;
    let mut t4856: f32 = 0.0;
    let mut t4857: f32 = 0.0;
    let mut t4858: bool = false;
    let mut t4866: f32 = 0.0;
    let mut t4867: f32 = 0.0;
    let mut t4868: f32 = 0.0;
    let mut t4869: f32 = 0.0;
    let mut t4870: f32 = 0.0;
    let mut t4871: f32 = 0.0;
    let mut t4872: f32 = 0.0;
    let mut t4873: f32 = 0.0;
    let mut t4874: f32 = 0.0;
    let mut t4875: f32 = 0.0;
    let mut t4876: f32 = 0.0;
    let mut t4877: f32 = 0.0;
    let mut t4878: f32 = 0.0;
    let mut t4879: f32 = 0.0;
    let mut t4880: f32 = 0.0;
    let mut t4881: f32 = 0.0;
    let mut t4882: f32 = 0.0;
    let mut t4883: f32 = 0.0;
    let mut t4884: f32 = 0.0;
    let mut t4885: f32 = 0.0;
    let mut t4886: f32 = 0.0;
    let mut t4887: f32 = 0.0;
    let mut t4888: f32 = 0.0;
    let mut t4889: f32 = 0.0;
    let mut t4890: f32 = 0.0;
    let mut t4891: f32 = 0.0;
    let mut t4892: f32 = 0.0;
    let mut t4893: f32 = 0.0;
    let mut t4894: f32 = 0.0;
    let mut t4895: f32 = 0.0;
    let mut t4896: f32 = 0.0;
    let mut t4897: f32 = 0.0;
    let mut t4898: f32 = 0.0;
    let mut t4899: f32 = 0.0;
    let mut t4900: f32 = 0.0;
    let mut t4901: f32 = 0.0;
    let mut t4859: bool = false;
    let mut t4860: f32 = 0.0;
    let mut t4861: f32 = 0.0;
    let mut t4862: f32 = 0.0;
    let mut t4863: f32 = 0.0;
    let mut t4864: f32 = 0.0;
    let mut t4865: f32 = 0.0;
    t4815 = (v.state.vec(0x58)[0] - origin[0]);
    t4816 = (v.state.vec(0x58)[1] - origin[1]);
    t4817 = (v.state.vec(0x58)[2] - origin[2]);
    t4821 = (t4815 * t4815);
    t4822 = (t4817 * t4817);
    t4823 = (t4821 + t4822);
    t4824 = v.param(24);
    t4825 = (t4824 + 3.0_f32);
    t4826 = (t4825 * t4825);
    t4827 = !(t4826 > t4823);
    if t4827 {
    } else {
        scratch[0] = axis[0];
        scratch[1] = axis[1];
        scratch[2] = axis[2];
        t4828 = (axis[1] * 0.0_f32);
        t4829 = (axis[0] * 0.0_f32);
        t4830 = (axis[2] * 0.0_f32);
        t4831 = (axis[2] - t4828);
        t4832 = (t4828 - axis[0]);
        t4833 = (t4829 - t4830);
        t4834 = (t4831 * t4831);
        t4835 = (t4833 * t4833);
        t4836 = (t4835 + t4834);
        t4837 = (t4832 * t4832);
        t4838 = (t4836 + t4837);
        t4839 = sqrt(t4838);
        t4840 = (t4839 + 0.0010000000474974513_f32);
        t4841 = (t4831 / t4840);
        t4842 = (t4833 / t4840);
        t4843 = (t4832 / t4840);
        t4844 = (t4841 * axis[1]);
        t4845 = (t4842 * axis[0]);
        t4846 = (t4841 * axis[2]);
        t4847 = (t4845 - t4844);
        t4848 = (t4842 * axis[2]);
        t4849 = (t4843 * axis[1]);
        t4850 = (t4843 * axis[0]);
        t4851 = (t4849 - t4848);
        t4852 = (t4846 - t4850);
        t4853 = (t4816 * axis[1]);
        t4854 = (t4815 * axis[0]);
        t4855 = (t4817 * axis[2]);
        t4856 = (t4854 + t4853);
        t4857 = (t4856 + t4855);
        t4858 = !(t4857 > -2.5999999046325684_f32);
        if t4858 {
        } else {
            t4859 = !(2.5999999046325684_f32 > t4857);
            if t4859 {
            } else {
                geometry_contact(
                    v,
                    w,
                    "plane",
                    [origin[0], origin[1], origin[2]],
                    Some([t4841, t4842, t4843]),
                    Response {
                        thickness: 0.4000000059604645_f32,
                        friction: 1.0_f32,
                        bounce: 1.5_f32,
                        correction: 1.0_f32,
                    },
                    0,
                );
                t4860 = (t4851 * 0.800000011920929_f32);
                t4861 = (t4852 * 0.800000011920929_f32);
                t4862 = (t4847 * 0.800000011920929_f32);
                t4863 = (t4860 + origin[0]);
                t4864 = (t4861 + origin[1]);
                t4865 = (t4862 + origin[2]);
                geometry_contact(
                    v,
                    w,
                    "line",
                    [t4863, t4864, t4865],
                    Some([axis[0], axis[1], axis[2]]),
                    Response {
                        thickness: 0.4000000059604645_f32,
                        friction: 1.0_f32,
                        bounce: 1.5_f32,
                        correction: 1.0_f32,
                    },
                    0,
                );
            }
        }
        t4866 = (axis[0] * 2.5999999046325684_f32);
        t4867 = (axis[1] * 2.5999999046325684_f32);
        t4868 = (axis[2] * 2.5999999046325684_f32);
        t4869 = (t4866 + origin[0]);
        t4870 = (t4867 + origin[1]);
        t4871 = (t4868 + origin[2]);
        geometry_contact(
            v,
            w,
            "line",
            [t4869, t4870, t4871],
            Some([t4851, t4852, t4847]),
            Response {
                thickness: 0.4000000059604645_f32,
                friction: 1.0_f32,
                bounce: 1.5_f32,
                correction: 1.0_f32,
            },
            0,
        );
        t4872 = (axis[0] * 2.5999999046325684_f32);
        t4873 = (axis[1] * 2.5999999046325684_f32);
        t4874 = (axis[2] * 2.5999999046325684_f32);
        t4875 = (origin[0] - t4872);
        t4876 = (origin[1] - t4873);
        t4877 = (origin[2] - t4874);
        geometry_contact(
            v,
            w,
            "line",
            [t4875, t4876, t4877],
            Some([t4851, t4852, t4847]),
            Response {
                thickness: 0.4000000059604645_f32,
                friction: 1.0_f32,
                bounce: 1.5_f32,
                correction: 1.0_f32,
            },
            0,
        );
        t4878 = (axis[0] * 2.5999999046325684_f32);
        t4879 = (axis[1] * 2.5999999046325684_f32);
        t4880 = (axis[2] * 2.5999999046325684_f32);
        t4881 = (t4851 * 0.800000011920929_f32);
        t4882 = (t4852 * 0.800000011920929_f32);
        t4883 = (t4847 * 0.800000011920929_f32);
        t4884 = (t4881 + origin[0]);
        t4885 = (t4882 + origin[1]);
        t4886 = (t4883 + origin[2]);
        t4887 = (t4878 + t4884);
        t4888 = (t4879 + t4885);
        t4889 = (t4880 + t4886);
        geometry_contact(
            v,
            w,
            "point",
            [t4887, t4888, t4889],
            None,
            Response {
                thickness: 0.4000000059604645_f32,
                friction: 1.0_f32,
                bounce: 1.5_f32,
                correction: 1.0_f32,
            },
            0,
        );
        t4890 = (axis[0] * 2.5999999046325684_f32);
        t4891 = (axis[1] * 2.5999999046325684_f32);
        t4892 = (axis[2] * 2.5999999046325684_f32);
        t4893 = (t4851 * 0.800000011920929_f32);
        t4894 = (t4852 * 0.800000011920929_f32);
        t4895 = (t4847 * 0.800000011920929_f32);
        t4896 = (t4893 + origin[0]);
        t4897 = (t4894 + origin[1]);
        t4898 = (t4895 + origin[2]);
        t4899 = (t4896 - t4890);
        t4900 = (t4897 - t4891);
        t4901 = (t4898 - t4892);
        geometry_contact(
            v,
            w,
            "point",
            [t4899, t4900, t4901],
            None,
            Response {
                thickness: 0.4000000059604645_f32,
                friction: 1.0_f32,
                bounce: 1.5_f32,
                correction: 1.0_f32,
            },
            0,
        );
    }
    return;
}
fn kind_34(v: &mut Vehicle, w: &mut World, origin: V3, axis: V3, scratch: &mut V3) {
    let mut t4902: f32 = 0.0;
    let mut t4903: f32 = 0.0;
    let mut t4904: f32 = 0.0;
    let mut t4908: f32 = 0.0;
    let mut t4909: f32 = 0.0;
    let mut t4910: f32 = 0.0;
    let mut t4911: f32 = 0.0;
    let mut t4912: f32 = 0.0;
    let mut t4913: f32 = 0.0;
    let mut t4914: bool = false;
    let mut t4915: f32 = 0.0;
    let mut t4916: f32 = 0.0;
    let mut t4917: f32 = 0.0;
    let mut t4918: f32 = 0.0;
    let mut t4919: f32 = 0.0;
    let mut t4920: f32 = 0.0;
    let mut t4921: f32 = 0.0;
    let mut t4922: f32 = 0.0;
    let mut t4923: f32 = 0.0;
    let mut t4924: f32 = 0.0;
    let mut t4925: f32 = 0.0;
    let mut t4926: f32 = 0.0;
    let mut t4927: f32 = 0.0;
    let mut t4928: f32 = 0.0;
    let mut t4929: f32 = 0.0;
    let mut t4930: f32 = 0.0;
    let mut t4931: f32 = 0.0;
    let mut t4932: f32 = 0.0;
    let mut t4933: f32 = 0.0;
    let mut t4934: f32 = 0.0;
    let mut t4935: f32 = 0.0;
    let mut t4936: f32 = 0.0;
    let mut t4937: f32 = 0.0;
    let mut t4938: f32 = 0.0;
    let mut t4939: f32 = 0.0;
    let mut t4940: f32 = 0.0;
    let mut t4941: f32 = 0.0;
    let mut t4942: f32 = 0.0;
    let mut t4943: f32 = 0.0;
    let mut t4944: f32 = 0.0;
    let mut t4945: f32 = 0.0;
    let mut t4946: f32 = 0.0;
    let mut t4947: f32 = 0.0;
    let mut t4948: f32 = 0.0;
    let mut t4949: f32 = 0.0;
    let mut t4950: bool = false;
    let mut t4975: bool = false;
    let mut t5010: f32 = 0.0;
    let mut t5011: f32 = 0.0;
    let mut t5012: f32 = 0.0;
    let mut t5013: f32 = 0.0;
    let mut t5014: f32 = 0.0;
    let mut t5015: f32 = 0.0;
    let mut t5016: f32 = 0.0;
    let mut t5017: f32 = 0.0;
    let mut t5018: f32 = 0.0;
    let mut t5019: f32 = 0.0;
    let mut t5020: f32 = 0.0;
    let mut t5021: f32 = 0.0;
    let mut t5022: f32 = 0.0;
    let mut t5023: f32 = 0.0;
    let mut t5024: f32 = 0.0;
    let mut t5025: f32 = 0.0;
    let mut t5026: f32 = 0.0;
    let mut t5027: f32 = 0.0;
    let mut t5028: f32 = 0.0;
    let mut t5029: f32 = 0.0;
    let mut t5030: f32 = 0.0;
    let mut t5031: f32 = 0.0;
    let mut t5032: f32 = 0.0;
    let mut t5033: f32 = 0.0;
    let mut t5034: f32 = 0.0;
    let mut t5035: f32 = 0.0;
    let mut t5036: f32 = 0.0;
    let mut t5037: f32 = 0.0;
    let mut t5038: f32 = 0.0;
    let mut t5039: f32 = 0.0;
    let mut t5040: f32 = 0.0;
    let mut t5041: f32 = 0.0;
    let mut t5042: f32 = 0.0;
    let mut t5043: f32 = 0.0;
    let mut t5044: f32 = 0.0;
    let mut t5045: f32 = 0.0;
    let mut t5046: f32 = 0.0;
    let mut t5047: f32 = 0.0;
    let mut t5048: f32 = 0.0;
    let mut t5049: f32 = 0.0;
    let mut t5050: f32 = 0.0;
    let mut t5051: f32 = 0.0;
    let mut t5052: f32 = 0.0;
    let mut t5053: f32 = 0.0;
    let mut t5054: f32 = 0.0;
    let mut t4951: bool = false;
    let mut t4976: f32 = 0.0;
    let mut t4977: f32 = 0.0;
    let mut t4978: f32 = 0.0;
    let mut t4979: f32 = 0.0;
    let mut t4980: f32 = 0.0;
    let mut t4981: f32 = 0.0;
    let mut t4982: f32 = 0.0;
    let mut t4983: f32 = 0.0;
    let mut t4984: f32 = 0.0;
    let mut t4985: f32 = 0.0;
    let mut t4986: f32 = 0.0;
    let mut t4987: f32 = 0.0;
    let mut t4988: f32 = 0.0;
    let mut t4989: f32 = 0.0;
    let mut t4990: f32 = 0.0;
    let mut t4991: f32 = 0.0;
    let mut t4992: f32 = 0.0;
    let mut t4993: f32 = 0.0;
    let mut t4994: f32 = 0.0;
    let mut t4995: f32 = 0.0;
    let mut t4996: f32 = 0.0;
    let mut t4997: f32 = 0.0;
    let mut t4998: f32 = 0.0;
    let mut t4999: f32 = 0.0;
    let mut t5000: f32 = 0.0;
    let mut t5001: f32 = 0.0;
    let mut t5002: f32 = 0.0;
    let mut t5003: f32 = 0.0;
    let mut t5004: f32 = 0.0;
    let mut t5005: f32 = 0.0;
    let mut t4952: bool = false;
    let mut t4953: f32 = 0.0;
    let mut t4954: f32 = 0.0;
    let mut t4955: f32 = 0.0;
    let mut t4956: f32 = 0.0;
    let mut t4957: f32 = 0.0;
    let mut t4958: f32 = 0.0;
    let mut t4959: f32 = 0.0;
    let mut t4960: f32 = 0.0;
    let mut t4961: f32 = 0.0;
    let mut t4962: f32 = 0.0;
    let mut t4963: f32 = 0.0;
    let mut t4964: f32 = 0.0;
    let mut t4965: f32 = 0.0;
    let mut t4966: f32 = 0.0;
    let mut t4967: f32 = 0.0;
    let mut t4968: f32 = 0.0;
    let mut t4969: f32 = 0.0;
    let mut t4970: f32 = 0.0;
    t4902 = (v.state.vec(0x58)[0] - origin[0]);
    t4903 = (v.state.vec(0x58)[1] - origin[1]);
    t4904 = (v.state.vec(0x58)[2] - origin[2]);
    t4908 = (t4902 * t4902);
    t4909 = (t4904 * t4904);
    t4910 = (t4908 + t4909);
    t4911 = v.param(24);
    t4912 = (t4911 + 2.0_f32);
    t4913 = (t4912 * t4912);
    t4914 = !(t4913 > t4910);
    if t4914 {
    } else {
        scratch[0] = axis[0];
        scratch[1] = axis[1];
        t4915 = (axis[1] * 0.0_f32);
        scratch[2] = axis[2];
        t4916 = (axis[0] * 0.0_f32);
        t4917 = (t4915 - axis[0]);
        t4918 = (axis[2] * 0.0_f32);
        t4919 = (axis[2] - t4915);
        t4920 = (t4916 - t4918);
        t4921 = (t4917 * t4917);
        t4922 = (t4919 * t4919);
        t4923 = (t4920 * t4920);
        t4924 = (t4922 + t4923);
        t4925 = (t4924 + t4921);
        t4926 = sqrt(t4925);
        t4927 = (t4926 + 0.0010000000474974513_f32);
        t4928 = (t4920 / t4927);
        t4929 = (t4919 / t4927);
        t4930 = (t4917 / t4927);
        t4931 = (t4928 * axis[0]);
        t4932 = (t4929 * axis[1]);
        t4933 = (t4929 * axis[2]);
        t4934 = (t4931 - t4932);
        t4935 = (t4930 * axis[1]);
        t4936 = (t4930 * axis[0]);
        t4937 = (t4933 - t4936);
        t4938 = (t4928 * axis[2]);
        t4939 = (t4935 - t4938);
        t4940 = (t4902 * axis[0]);
        t4941 = (t4903 * axis[1]);
        t4942 = (t4903 * t4937);
        t4943 = (t4940 + t4941);
        t4944 = (t4904 * axis[2]);
        t4945 = (t4943 + t4944);
        t4946 = (t4902 * t4939);
        t4947 = (t4942 + t4946);
        t4948 = (t4904 * t4934);
        t4949 = (t4947 + t4948);
        t4950 = !(t4945 > -1.600000023841858_f32);
        if t4950 {
        } else {
            t4951 = !(1.600000023841858_f32 > t4945);
            if t4951 {
            } else {
                t4952 = !(1.100000023841858_f32 > t4949);
                if t4952 {
                } else {
                    geometry_contact(
                        v,
                        w,
                        "plane",
                        [origin[0], origin[1], origin[2]],
                        Some([t4929, t4928, t4930]),
                        Response {
                            thickness: 0.800000011920929_f32,
                            friction: 1.0_f32,
                            bounce: 0.10000000149011612_f32,
                            correction: 0.009999999776482582_f32,
                        },
                        0,
                    );
                }
                t4953 = (t4939 * 0.800000011920929_f32);
                t4954 = (t4929 * 0.4000000059604645_f32);
                t4955 = (t4928 * 0.4000000059604645_f32);
                t4956 = (t4930 * 0.4000000059604645_f32);
                t4957 = (t4937 * 0.800000011920929_f32);
                t4958 = (t4934 * 0.800000011920929_f32);
                t4959 = (origin[0] + t4953);
                t4960 = (origin[1] + t4957);
                t4961 = (origin[2] + t4958);
                t4962 = (t4959 + t4954);
                t4963 = (t4960 + t4955);
                t4964 = (t4961 + t4956);
                geometry_contact(
                    v,
                    w,
                    "line",
                    [t4962, t4963, t4964],
                    Some([axis[0], axis[1], axis[2]]),
                    Response {
                        thickness: 0.4000000059604645_f32,
                        friction: 1.0_f32,
                        bounce: 0.10000000149011612_f32,
                        correction: 0.009999999776482582_f32,
                    },
                    0,
                );
                t4965 = (origin[0] + t4953);
                t4966 = (origin[1] + t4957);
                t4967 = (origin[2] + t4958);
                t4968 = (t4965 - t4954);
                t4969 = (t4966 - t4955);
                t4970 = (t4967 - t4956);
                geometry_contact(
                    v,
                    w,
                    "line",
                    [t4968, t4969, t4970],
                    Some([axis[0], axis[1], axis[2]]),
                    Response {
                        thickness: 0.4000000059604645_f32,
                        friction: 1.0_f32,
                        bounce: 0.10000000149011612_f32,
                        correction: 0.009999999776482582_f32,
                    },
                    0,
                );
            }
        }
        t4975 = !(1.100000023841858_f32 > t4949);
        if t4975 {
        } else {
            t4976 = (axis[0] * 1.600000023841858_f32);
            t4977 = (t4929 * 0.4000000059604645_f32);
            t4978 = (t4928 * 0.4000000059604645_f32);
            t4979 = (t4930 * 0.4000000059604645_f32);
            t4980 = (axis[1] * 1.600000023841858_f32);
            t4981 = (axis[2] * 1.600000023841858_f32);
            t4982 = (origin[0] + t4976);
            t4983 = (origin[1] + t4980);
            t4984 = (origin[2] + t4981);
            t4985 = (t4982 + t4977);
            t4986 = (t4983 + t4978);
            t4987 = (t4984 + t4979);
            geometry_contact(
                v,
                w,
                "line",
                [t4985, t4986, t4987],
                Some([t4939, t4937, t4934]),
                Response {
                    thickness: 0.4000000059604645_f32,
                    friction: 1.0_f32,
                    bounce: 0.10000000149011612_f32,
                    correction: 0.009999999776482582_f32,
                },
                0,
            );
            t4988 = (origin[0] - t4976);
            t4989 = (origin[1] - t4980);
            t4990 = (origin[2] - t4981);
            t4991 = (t4988 + t4977);
            t4992 = (t4989 + t4978);
            t4993 = (t4990 + t4979);
            geometry_contact(
                v,
                w,
                "line",
                [t4991, t4992, t4993],
                Some([t4939, t4937, t4934]),
                Response {
                    thickness: 0.4000000059604645_f32,
                    friction: 1.0_f32,
                    bounce: 0.10000000149011612_f32,
                    correction: 0.009999999776482582_f32,
                },
                0,
            );
            t4994 = (t4976 + origin[0]);
            t4995 = (origin[1] + t4980);
            t4996 = (origin[2] + t4981);
            t4997 = (t4994 - t4977);
            t4998 = (t4995 - t4978);
            t4999 = (t4996 - t4979);
            geometry_contact(
                v,
                w,
                "line",
                [t4997, t4998, t4999],
                Some([t4939, t4937, t4934]),
                Response {
                    thickness: 0.4000000059604645_f32,
                    friction: 1.0_f32,
                    bounce: 0.10000000149011612_f32,
                    correction: 0.009999999776482582_f32,
                },
                0,
            );
            t5000 = (origin[0] - t4976);
            t5001 = (origin[1] - t4980);
            t5002 = (origin[2] - t4981);
            t5003 = (t5000 - t4977);
            t5004 = (t5001 - t4978);
            t5005 = (t5002 - t4979);
            geometry_contact(
                v,
                w,
                "line",
                [t5003, t5004, t5005],
                Some([t4939, t4937, t4934]),
                Response {
                    thickness: 0.4000000059604645_f32,
                    friction: 1.0_f32,
                    bounce: 0.10000000149011612_f32,
                    correction: 0.009999999776482582_f32,
                },
                0,
            );
        }
        t5010 = (t4928 * 0.4000000059604645_f32);
        t5011 = (t4930 * 0.4000000059604645_f32);
        t5012 = (t4929 * 0.4000000059604645_f32);
        t5013 = (axis[1] * 1.600000023841858_f32);
        t5014 = (axis[0] * 1.600000023841858_f32);
        t5015 = (axis[2] * 1.600000023841858_f32);
        t5016 = (t4939 * 0.800000011920929_f32);
        t5017 = (t4937 * 0.800000011920929_f32);
        t5018 = (origin[0] + t5016);
        t5019 = (t4934 * 0.800000011920929_f32);
        t5020 = (origin[2] + t5019);
        t5021 = (origin[1] + t5017);
        t5022 = (t5018 + t5014);
        t5023 = (t5020 + t5015);
        t5024 = (t5021 + t5013);
        t5025 = (t5022 + t5012);
        t5026 = (t5023 + t5011);
        t5027 = (t5024 + t5010);
        geometry_contact(
            v,
            w,
            "point",
            [t5025, t5027, t5026],
            None,
            Response {
                thickness: 0.4000000059604645_f32,
                friction: 1.0_f32,
                bounce: 0.10000000149011612_f32,
                correction: 0.009999999776482582_f32,
            },
            0,
        );
        t5028 = (t5016 + origin[0]);
        t5029 = (origin[1] + t5017);
        t5030 = (origin[2] + t5019);
        t5031 = (t5028 - t5014);
        t5032 = (t5029 - t5013);
        t5033 = (t5030 - t5015);
        t5034 = (t5031 + t5012);
        t5035 = (t5032 + t5010);
        t5036 = (t5033 + t5011);
        geometry_contact(
            v,
            w,
            "point",
            [t5034, t5035, t5036],
            None,
            Response {
                thickness: 0.4000000059604645_f32,
                friction: 1.0_f32,
                bounce: 0.10000000149011612_f32,
                correction: 0.009999999776482582_f32,
            },
            0,
        );
        t5037 = (t5016 + origin[0]);
        t5038 = (origin[1] + t5017);
        t5039 = (origin[2] + t5019);
        t5040 = (t5037 + t5014);
        t5041 = (t5038 + t5013);
        t5042 = (t5039 + t5015);
        t5043 = (t5040 - t5012);
        t5044 = (t5041 - t5010);
        t5045 = (t5042 - t5011);
        geometry_contact(
            v,
            w,
            "point",
            [t5043, t5044, t5045],
            None,
            Response {
                thickness: 0.4000000059604645_f32,
                friction: 1.0_f32,
                bounce: 0.10000000149011612_f32,
                correction: 0.009999999776482582_f32,
            },
            0,
        );
        t5046 = (t5016 + origin[0]);
        t5047 = (origin[1] + t5017);
        t5048 = (origin[2] + t5019);
        t5049 = (t5046 - t5014);
        t5050 = (t5047 - t5013);
        t5051 = (t5048 - t5015);
        t5052 = (t5049 - t5012);
        t5053 = (t5050 - t5010);
        t5054 = (t5051 - t5011);
        geometry_contact(
            v,
            w,
            "point",
            [t5052, t5053, t5054],
            None,
            Response {
                thickness: 0.4000000059604645_f32,
                friction: 1.0_f32,
                bounce: 0.10000000149011612_f32,
                correction: 0.009999999776482582_f32,
            },
            0,
        );
    }
    return;
}
fn kind_35(v: &mut Vehicle, w: &mut World, origin: V3, axis: V3, scratch: &mut V3) {
    let mut t5055: f32 = 0.0;
    let mut t5056: f32 = 0.0;
    let mut t5057: f32 = 0.0;
    let mut t5061: f32 = 0.0;
    let mut t5062: f32 = 0.0;
    let mut t5063: f32 = 0.0;
    let mut t5064: f32 = 0.0;
    let mut t5065: f32 = 0.0;
    let mut t5066: f32 = 0.0;
    let mut t5067: bool = false;
    let mut t5068: f32 = 0.0;
    let mut t5069: f32 = 0.0;
    let mut t5070: f32 = 0.0;
    let mut t5071: f32 = 0.0;
    let mut t5072: f32 = 0.0;
    let mut t5073: f32 = 0.0;
    let mut t5074: f32 = 0.0;
    let mut t5075: f32 = 0.0;
    let mut t5076: f32 = 0.0;
    let mut t5077: f32 = 0.0;
    let mut t5078: f32 = 0.0;
    let mut t5079: f32 = 0.0;
    let mut t5080: f32 = 0.0;
    let mut t5081: f32 = 0.0;
    let mut t5082: f32 = 0.0;
    let mut t5083: f32 = 0.0;
    let mut t5084: f32 = 0.0;
    let mut t5085: f32 = 0.0;
    let mut t5086: f32 = 0.0;
    let mut t5087: f32 = 0.0;
    let mut t5088: f32 = 0.0;
    let mut t5089: f32 = 0.0;
    let mut t5090: f32 = 0.0;
    let mut t5091: f32 = 0.0;
    let mut t5092: f32 = 0.0;
    let mut t5093: f32 = 0.0;
    let mut t5094: f32 = 0.0;
    let mut t5095: f32 = 0.0;
    let mut t5096: f32 = 0.0;
    let mut t5097: f32 = 0.0;
    let mut t5098: f32 = 0.0;
    let mut t5099: f32 = 0.0;
    let mut t5100: f32 = 0.0;
    let mut t5101: f32 = 0.0;
    let mut t5102: f32 = 0.0;
    let mut t5103: bool = false;
    let mut t5130: bool = false;
    let mut t5165: f32 = 0.0;
    let mut t5166: f32 = 0.0;
    let mut t5167: f32 = 0.0;
    let mut t5168: f32 = 0.0;
    let mut t5169: f32 = 0.0;
    let mut t5170: f32 = 0.0;
    let mut t5171: f32 = 0.0;
    let mut t5172: f32 = 0.0;
    let mut t5173: f32 = 0.0;
    let mut t5174: f32 = 0.0;
    let mut t5175: f32 = 0.0;
    let mut t5176: f32 = 0.0;
    let mut t5177: f32 = 0.0;
    let mut t5178: f32 = 0.0;
    let mut t5179: f32 = 0.0;
    let mut t5180: f32 = 0.0;
    let mut t5181: f32 = 0.0;
    let mut t5182: f32 = 0.0;
    let mut t5183: f32 = 0.0;
    let mut t5184: f32 = 0.0;
    let mut t5185: f32 = 0.0;
    let mut t5186: f32 = 0.0;
    let mut t5187: f32 = 0.0;
    let mut t5188: f32 = 0.0;
    let mut t5189: f32 = 0.0;
    let mut t5190: f32 = 0.0;
    let mut t5191: f32 = 0.0;
    let mut t5192: f32 = 0.0;
    let mut t5193: f32 = 0.0;
    let mut t5194: f32 = 0.0;
    let mut t5195: f32 = 0.0;
    let mut t5196: f32 = 0.0;
    let mut t5197: f32 = 0.0;
    let mut t5198: f32 = 0.0;
    let mut t5199: f32 = 0.0;
    let mut t5200: f32 = 0.0;
    let mut t5201: f32 = 0.0;
    let mut t5202: f32 = 0.0;
    let mut t5203: f32 = 0.0;
    let mut t5204: f32 = 0.0;
    let mut t5205: f32 = 0.0;
    let mut t5206: f32 = 0.0;
    let mut t5207: f32 = 0.0;
    let mut t5208: f32 = 0.0;
    let mut t5209: f32 = 0.0;
    let mut t5104: bool = false;
    let mut t5131: f32 = 0.0;
    let mut t5132: f32 = 0.0;
    let mut t5133: f32 = 0.0;
    let mut t5134: f32 = 0.0;
    let mut t5135: f32 = 0.0;
    let mut t5136: f32 = 0.0;
    let mut t5137: f32 = 0.0;
    let mut t5138: f32 = 0.0;
    let mut t5139: f32 = 0.0;
    let mut t5140: f32 = 0.0;
    let mut t5141: f32 = 0.0;
    let mut t5142: f32 = 0.0;
    let mut t5143: f32 = 0.0;
    let mut t5144: f32 = 0.0;
    let mut t5145: f32 = 0.0;
    let mut t5146: f32 = 0.0;
    let mut t5147: f32 = 0.0;
    let mut t5148: f32 = 0.0;
    let mut t5149: f32 = 0.0;
    let mut t5150: f32 = 0.0;
    let mut t5151: f32 = 0.0;
    let mut t5152: f32 = 0.0;
    let mut t5153: f32 = 0.0;
    let mut t5154: f32 = 0.0;
    let mut t5155: f32 = 0.0;
    let mut t5156: f32 = 0.0;
    let mut t5157: f32 = 0.0;
    let mut t5158: f32 = 0.0;
    let mut t5159: f32 = 0.0;
    let mut t5160: f32 = 0.0;
    let mut t5105: bool = false;
    let mut t5106: f32 = 0.0;
    let mut t5107: f32 = 0.0;
    let mut t5108: f32 = 0.0;
    let mut t5109: f32 = 0.0;
    let mut t5110: f32 = 0.0;
    let mut t5111: f32 = 0.0;
    let mut t5112: f32 = 0.0;
    let mut t5113: f32 = 0.0;
    let mut t5114: f32 = 0.0;
    let mut t5115: f32 = 0.0;
    let mut t5116: f32 = 0.0;
    let mut t5117: f32 = 0.0;
    let mut t5118: f32 = 0.0;
    let mut t5119: f32 = 0.0;
    let mut t5120: f32 = 0.0;
    let mut t5121: f32 = 0.0;
    let mut t5122: f32 = 0.0;
    let mut t5123: f32 = 0.0;
    t5055 = (v.state.vec(0x58)[0] - origin[0]);
    t5056 = (v.state.vec(0x58)[1] - origin[1]);
    t5057 = (v.state.vec(0x58)[2] - origin[2]);
    t5061 = (t5055 * t5055);
    t5062 = (t5057 * t5057);
    t5063 = (t5061 + t5062);
    t5064 = v.param(24);
    t5065 = (t5064 + 1.0_f32);
    t5066 = (t5065 * t5065);
    t5067 = !(t5066 > t5063);
    if t5067 {
    } else {
        scratch[0] = axis[0];
        scratch[1] = axis[1];
        t5068 = (axis[1] * 0.0_f32);
        scratch[2] = axis[2];
        t5069 = (axis[0] * 0.0_f32);
        t5070 = (t5068 - axis[0]);
        t5071 = (axis[2] * 0.0_f32);
        t5072 = (axis[2] - t5068);
        t5073 = (t5069 - t5071);
        t5074 = (t5070 * t5070);
        t5075 = (t5072 * t5072);
        t5076 = (t5073 * t5073);
        t5077 = (t5075 + t5076);
        t5078 = (t5077 + t5074);
        t5079 = sqrt(t5078);
        t5080 = (t5079 + 0.0010000000474974513_f32);
        t5081 = (t5072 / t5080);
        t5082 = (t5073 / t5080);
        t5083 = (t5070 / t5080);
        t5084 = (t5081 * axis[1]);
        t5085 = (t5082 * axis[0]);
        t5086 = (t5081 * axis[2]);
        t5087 = (t5085 - t5084);
        t5088 = (t5083 * axis[1]);
        t5089 = (t5083 * axis[0]);
        t5090 = (t5086 - t5089);
        t5091 = (t5082 * axis[2]);
        t5092 = (t5088 - t5091);
        t5093 = (t5055 * axis[0]);
        t5094 = (t5056 * axis[1]);
        t5095 = (t5055 * t5092);
        t5096 = (t5093 + t5094);
        t5097 = (t5057 * axis[2]);
        t5098 = (t5096 + t5097);
        t5099 = (t5090 * t5056);
        t5100 = (t5099 + t5095);
        t5101 = (t5087 * t5057);
        t5102 = (t5100 + t5101);
        t5103 = !(t5098 > -0.800000011920929_f32);
        if t5103 {
        } else {
            t5104 = !(0.800000011920929_f32 > t5098);
            if t5104 {
            } else {
                t5105 = !(1.100000023841858_f32 > t5102);
                if t5105 {
                } else {
                    geometry_contact(
                        v,
                        w,
                        "plane",
                        [origin[0], origin[1], origin[2]],
                        Some([t5081, t5082, t5083]),
                        Response {
                            thickness: 0.800000011920929_f32,
                            friction: 1.0_f32,
                            bounce: 0.10000000149011612_f32,
                            correction: 0.009999999776482582_f32,
                        },
                        0,
                    );
                }
                t5106 = (t5092 * 0.800000011920929_f32);
                t5107 = (t5081 * 0.4000000059604645_f32);
                t5108 = (t5082 * 0.4000000059604645_f32);
                t5109 = (t5083 * 0.4000000059604645_f32);
                t5110 = (t5090 * 0.800000011920929_f32);
                t5111 = (t5087 * 0.800000011920929_f32);
                t5112 = (t5106 + origin[0]);
                t5113 = (origin[1] + t5110);
                t5114 = (origin[2] + t5111);
                t5115 = (t5112 + t5107);
                t5116 = (t5113 + t5108);
                t5117 = (t5114 + t5109);
                geometry_contact(
                    v,
                    w,
                    "line",
                    [t5115, t5116, t5117],
                    Some([axis[0], axis[1], axis[2]]),
                    Response {
                        thickness: 0.4000000059604645_f32,
                        friction: 1.0_f32,
                        bounce: 0.10000000149011612_f32,
                        correction: 0.009999999776482582_f32,
                    },
                    0,
                );
                t5118 = (t5106 + origin[0]);
                t5119 = (origin[1] + t5110);
                t5120 = (origin[2] + t5111);
                t5121 = (t5118 - t5107);
                t5122 = (t5119 - t5108);
                t5123 = (t5120 - t5109);
                geometry_contact(
                    v,
                    w,
                    "line",
                    [t5121, t5122, t5123],
                    Some([axis[0], axis[1], axis[2]]),
                    Response {
                        thickness: 0.4000000059604645_f32,
                        friction: 1.0_f32,
                        bounce: 0.10000000149011612_f32,
                        correction: 0.009999999776482582_f32,
                    },
                    0,
                );
            }
        }
        t5130 = !(1.100000023841858_f32 > t5102);
        if t5130 {
        } else {
            t5131 = (axis[0] * 1.600000023841858_f32);
            t5132 = (t5081 * 0.4000000059604645_f32);
            t5133 = (t5082 * 0.4000000059604645_f32);
            t5134 = (t5083 * 0.4000000059604645_f32);
            t5135 = (axis[1] * 1.600000023841858_f32);
            t5136 = (axis[2] * 1.600000023841858_f32);
            t5137 = (t5131 + origin[0]);
            t5138 = (origin[1] + t5135);
            t5139 = (origin[2] + t5136);
            t5140 = (t5137 + t5132);
            t5141 = (t5138 + t5133);
            t5142 = (t5139 + t5134);
            geometry_contact(
                v,
                w,
                "line",
                [t5140, t5141, t5142],
                Some([t5092, t5090, t5087]),
                Response {
                    thickness: 0.4000000059604645_f32,
                    friction: 1.0_f32,
                    bounce: 0.10000000149011612_f32,
                    correction: 0.009999999776482582_f32,
                },
                0,
            );
            t5143 = (origin[0] - t5131);
            t5144 = (origin[1] - t5135);
            t5145 = (origin[2] - t5136);
            t5146 = (t5143 + t5132);
            t5147 = (t5144 + t5133);
            t5148 = (t5145 + t5134);
            geometry_contact(
                v,
                w,
                "line",
                [t5146, t5147, t5148],
                Some([t5092, t5090, t5087]),
                Response {
                    thickness: 0.4000000059604645_f32,
                    friction: 1.0_f32,
                    bounce: 0.10000000149011612_f32,
                    correction: 0.009999999776482582_f32,
                },
                0,
            );
            t5149 = (t5131 + origin[0]);
            t5150 = (origin[1] + t5135);
            t5151 = (origin[2] + t5136);
            t5152 = (t5149 - t5132);
            t5153 = (t5150 - t5133);
            t5154 = (t5151 - t5134);
            geometry_contact(
                v,
                w,
                "line",
                [t5152, t5153, t5154],
                Some([t5092, t5090, t5087]),
                Response {
                    thickness: 0.4000000059604645_f32,
                    friction: 1.0_f32,
                    bounce: 0.10000000149011612_f32,
                    correction: 0.009999999776482582_f32,
                },
                0,
            );
            t5155 = (origin[0] - t5131);
            t5156 = (origin[1] - t5135);
            t5157 = (origin[2] - t5136);
            t5158 = (t5155 - t5132);
            t5159 = (t5156 - t5133);
            t5160 = (t5157 - t5134);
            geometry_contact(
                v,
                w,
                "line",
                [t5158, t5159, t5160],
                Some([t5092, t5090, t5087]),
                Response {
                    thickness: 0.4000000059604645_f32,
                    friction: 1.0_f32,
                    bounce: 0.10000000149011612_f32,
                    correction: 0.009999999776482582_f32,
                },
                0,
            );
        }
        t5165 = (t5082 * 0.4000000059604645_f32);
        t5166 = (t5083 * 0.4000000059604645_f32);
        t5167 = (t5081 * 0.4000000059604645_f32);
        t5168 = (axis[1] * 1.600000023841858_f32);
        t5169 = (axis[0] * 1.600000023841858_f32);
        t5170 = (axis[2] * 1.600000023841858_f32);
        t5171 = (t5092 * 0.800000011920929_f32);
        t5172 = (t5090 * 0.800000011920929_f32);
        t5173 = (t5087 * 0.800000011920929_f32);
        t5174 = (t5171 + origin[0]);
        t5175 = (origin[2] + t5173);
        t5176 = (origin[1] + t5172);
        t5177 = (t5174 + t5169);
        t5178 = (t5175 + t5170);
        t5179 = (t5176 + t5168);
        t5180 = (t5177 + t5167);
        t5181 = (t5178 + t5166);
        t5182 = (t5179 + t5165);
        geometry_contact(
            v,
            w,
            "point",
            [t5180, t5182, t5181],
            None,
            Response {
                thickness: 0.4000000059604645_f32,
                friction: 1.0_f32,
                bounce: 0.10000000149011612_f32,
                correction: 0.009999999776482582_f32,
            },
            0,
        );
        t5183 = (t5171 + origin[0]);
        t5184 = (origin[1] + t5172);
        t5185 = (origin[2] + t5173);
        t5186 = (t5183 - t5169);
        t5187 = (t5184 - t5168);
        t5188 = (t5185 - t5170);
        t5189 = (t5186 + t5167);
        t5190 = (t5187 + t5165);
        t5191 = (t5188 + t5166);
        geometry_contact(
            v,
            w,
            "point",
            [t5189, t5190, t5191],
            None,
            Response {
                thickness: 0.4000000059604645_f32,
                friction: 1.0_f32,
                bounce: 0.10000000149011612_f32,
                correction: 0.009999999776482582_f32,
            },
            0,
        );
        t5192 = (t5171 + origin[0]);
        t5193 = (origin[1] + t5172);
        t5194 = (origin[2] + t5173);
        t5195 = (t5192 + t5169);
        t5196 = (t5193 + t5168);
        t5197 = (t5194 + t5170);
        t5198 = (t5195 - t5167);
        t5199 = (t5196 - t5165);
        t5200 = (t5197 - t5166);
        geometry_contact(
            v,
            w,
            "point",
            [t5198, t5199, t5200],
            None,
            Response {
                thickness: 0.4000000059604645_f32,
                friction: 1.0_f32,
                bounce: 0.10000000149011612_f32,
                correction: 0.009999999776482582_f32,
            },
            0,
        );
        t5201 = (t5171 + origin[0]);
        t5202 = (origin[1] + t5172);
        t5203 = (origin[2] + t5173);
        t5204 = (t5201 - t5169);
        t5205 = (t5202 - t5168);
        t5206 = (t5203 - t5170);
        t5207 = (t5204 - t5167);
        t5208 = (t5205 - t5165);
        t5209 = (t5206 - t5166);
        geometry_contact(
            v,
            w,
            "point",
            [t5207, t5208, t5209],
            None,
            Response {
                thickness: 0.4000000059604645_f32,
                friction: 1.0_f32,
                bounce: 0.10000000149011612_f32,
                correction: 0.009999999776482582_f32,
            },
            0,
        );
    }
    return;
}
pub fn dispatch(v: &mut Vehicle, w: &mut World, kind: u8, origin: V3, axis: V3, scratch: &mut V3) {
    match kind {
        1 => kind_1(v, w, origin, axis, scratch),
        2 => kind_2(v, w, origin, axis, scratch),
        3 => kind_3(v, w, origin, axis, scratch),
        4 => kind_4(v, w, origin, axis, scratch),
        5 => kind_5(v, w, origin, axis, scratch),
        6 => kind_6(v, w, origin, axis, scratch),
        7 => kind_7(v, w, origin, axis, scratch),
        8 => kind_8(v, w, origin, axis, scratch),
        9 => kind_9(v, w, origin, axis, scratch),
        10 => kind_10(v, w, origin, axis, scratch),
        11 => kind_11(v, w, origin, axis, scratch),
        12 => kind_12(v, w, origin, axis, scratch),
        13 => kind_13(v, w, origin, axis, scratch),
        14 => kind_14(v, w, origin, axis, scratch),
        15 => kind_15(v, w, origin, axis, scratch),
        16 => kind_16(v, w, origin, axis, scratch),
        17 => kind_17(v, w, origin, axis, scratch),
        18 => kind_18(v, w, origin, axis, scratch),
        19 => kind_19(v, w, origin, axis, scratch),
        20 => kind_20(v, w, origin, axis, scratch),
        21 => kind_21(v, w, origin, axis, scratch),
        22 => kind_22(v, w, origin, axis, scratch),
        23 => kind_23(v, w, origin, axis, scratch),
        24 => kind_24(v, w, origin, axis, scratch),
        25 => kind_25(v, w, origin, axis, scratch),
        26 => kind_26(v, w, origin, axis, scratch),
        27 => kind_27(v, w, origin, axis, scratch),
        28 => kind_28(v, w, origin, axis, scratch),
        29 => kind_29(v, w, origin, axis, scratch),
        30 => kind_30(v, w, origin, axis, scratch),
        31 => kind_31(v, w, origin, axis, scratch),
        34 => kind_34(v, w, origin, axis, scratch),
        35 => kind_35(v, w, origin, axis, scratch),
        _ => panic!("unsupported static geometry"),
    }
}
