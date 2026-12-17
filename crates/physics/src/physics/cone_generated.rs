#![allow(unused_assignments, unused_variables, unused_parens, clippy::all)]
use super::{math::*, records::ObjectRecord};
pub fn point(v: &mut ObjectRecord, origin: V3, thickness: f32, mass: f32) -> V3 {
    let mut result: [f32; 3] = [0.0; 3];
    let mut t1: f32 = 0.0;
    let mut t2: f32 = 0.0;
    let mut t3: f32 = 0.0;
    let mut t4: f32 = 0.0;
    let mut t5: f32 = 0.0;
    let mut t6: f32 = 0.0;
    let mut t7: f32 = 0.0;
    let mut t8: f32 = 0.0;
    let mut t9: f32 = 0.0;
    let mut t10: f32 = 0.0;
    let mut t11: f32 = 0.0;
    let mut t12: f32 = 0.0;
    let mut t13: f32 = 0.0;
    let mut t14: f32 = 0.0;
    let mut t15: bool = false;
    let mut t126: f32 = 0.0;
    let mut t127: f32 = 0.0;
    let mut t133: f32 = 0.0;
    let mut t137: f32 = 0.0;
    let mut t138: f32 = 0.0;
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
    let mut t51: f32 = 0.0;
    let mut t52: f32 = 0.0;
    let mut t53: f32 = 0.0;
    let mut t54: f32 = 0.0;
    let mut t58: bool = false;
    let mut t121: f32 = 0.0;
    let mut t59: bool = false;
    let mut t112: f32 = 0.0;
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
    let mut t72: bool = false;
    let mut t104: f32 = 0.0;
    let mut t73: f32 = 0.0;
    let mut t74: f32 = 0.0;
    let mut t75: f32 = 0.0;
    let mut t76: f32 = 0.0;
    let mut t77: f32 = 0.0;
    let mut t78: f32 = 0.0;
    let mut t79: f32 = 0.0;
    let mut t80: f32 = 0.0;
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
    result = [0.0_f32; 3];
    t1 = v.get(8);
    t2 = (t1 - origin[1]);
    t3 = v.get(4);
    t4 = (t3 - origin[0]);
    t5 = v.get(12);
    t6 = (t5 - origin[2]);
    t7 = (t2 * t2);
    t8 = (t4 * t4);
    t9 = v.get(48);
    t10 = (t9 + thickness);
    t11 = (t7 + t8);
    t12 = (t6 * t6);
    t13 = (t10 * t10);
    t14 = (t11 + t12);
    t15 = !(t13 > t14);
    if t15 {
    } else {
        t16 = sqrt(t14);
        t17 = (t16 + 0.0010000000474974513_f32);
        t18 = (t4 / t17);
        t19 = (t2 / t17);
        t20 = (t6 / t17);
        t21 = -(t2);
        t22 = (t19 * thickness);
        t23 = -(t6);
        t24 = -(t4);
        t25 = v.get(48);
        t26 = (t21 * t25);
        t27 = (t23 * t25);
        t28 = (t24 * t25);
        t29 = (t18 * thickness);
        t30 = (t26 - t22);
        t31 = (t20 * thickness);
        t32 = (t28 - t29);
        t33 = v.get(36);
        t34 = (t18 * t33);
        t35 = (t30 + t2);
        t36 = (t27 - t31);
        t37 = (t32 + t4);
        t38 = v.get(40);
        t39 = (t38 * t19);
        t40 = (t19 * t35);
        t41 = (t39 + t34);
        t42 = v.get(44);
        t43 = (t42 * t20);
        t44 = (t36 + t6);
        t45 = (t41 + t43);
        t46 = (t18 * t37);
        t47 = -(t45);
        t51 = (t40 + t46);
        t52 = (t20 * t44);
        t53 = (t51 + t52);
        t54 = -(t53);
        t58 = !(t54 > 0.0_f32);
        if t58 {
        } else {
            t59 = !(t47 > 0.0_f32);
            if t59 {
            } else {
                t60 = v.get(4);
                t61 = (t54 * t20);
                t62 = (t54 * t18);
                t63 = (t54 * t19);
                t64 = (t60 + t62);
                t65 = (t18 * t47);
                t66 = (t20 * t47);
                v.set(4, t64);
                t67 = v.get(8);
                t68 = (t67 + t63);
                t69 = (t19 * t47);
                v.set(8, t68);
                t70 = v.get(12);
                t71 = (t70 + t61);
                v.set(12, t71);
                t72 = !(0.0_f32 > mass);
                if t72 {
                    t73 = v.get(36);
                    t74 = (t73 + t65);
                    v.set(36, t74);
                    t75 = v.get(40);
                    t76 = (t75 + t69);
                    v.set(40, t76);
                    t77 = v.get(44);
                    t78 = (t77 + t66);
                    v.set(44, t78);
                } else {
                    t79 = v.get(32);
                    t80 = -(mass);
                    t84 = (t79 + t80);
                    t85 = (t69 * t80);
                    t86 = (t66 * t80);
                    t87 = (t65 * t80);
                    t88 = (t85 / t84);
                    t89 = (t86 / t84);
                    t90 = (t87 / t84);
                    t91 = v.get(36);
                    t92 = v.get(40);
                    t93 = (t88 + t92);
                    t94 = v.get(44);
                    t95 = (t89 + t94);
                    t96 = (t91 + t90);
                    v.set(40, t93);
                    v.set(44, t95);
                    v.set(36, t96);
                }
                t104 = if t72 { 0.0_f32 } else { t80 };
            }
            t112 = if t59 { 0.0_f32 } else { t104 };
        }
        t121 = if t58 { 0.0_f32 } else { t112 };
    }
    t126 = if t15 { 0.0_f32 } else { t19 };
    t127 = if t15 { 0.0_f32 } else { t20 };
    t133 = if t15 { 0.0_f32 } else { t121 };
    t137 = if t15 { 0.0_f32 } else { t18 };
    t138 = if t15 { 0.0_f32 } else { t47 };
    t142 = v.get(32);
    t143 = (t142 + t133);
    t144 = (t142 * 100.0_f32);
    t145 = (t144 * t126);
    t146 = (t144 * t127);
    t147 = (t144 * t137);
    t148 = (t145 * t138);
    t149 = (t147 * t138);
    t150 = (t146 * t138);
    t151 = (t149 * t133);
    t152 = (t148 * t133);
    t153 = (t150 * t133);
    t154 = (t151 / t143);
    t155 = (t152 / t143);
    t156 = (t153 / t143);
    result[0] = t154;
    result[1] = t155;
    result[2] = t156;
    return result;
}
pub fn line(v: &mut ObjectRecord, origin: V3, direction: V3, thickness: f32) {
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
    let mut t192: bool = false;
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
    let mut t229: bool = false;
    let mut t230: bool = false;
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
    t157 = (direction[0] * direction[0]);
    t158 = (direction[1] * direction[1]);
    t159 = (t158 + t157);
    t160 = (direction[2] * direction[2]);
    t161 = (t159 + t160);
    t162 = sqrt(t161);
    t163 = (t162 + 0.0010000000474974513_f32);
    t164 = v.get(4);
    t165 = (direction[0] / t163);
    t166 = (direction[1] / t163);
    t167 = v.get(8);
    t168 = (t164 - origin[0]);
    t169 = (t167 - origin[1]);
    t170 = (direction[2] / t163);
    t171 = v.get(12);
    t172 = (t171 - origin[2]);
    t173 = (t168 * t165);
    t174 = (t169 * t166);
    t175 = (t174 + t173);
    t176 = (t172 * t170);
    t177 = (t175 + t176);
    t178 = (t177 * t165);
    t179 = (t177 * t166);
    t180 = (t177 * t170);
    t181 = (t168 - t178);
    t182 = (t169 - t179);
    t183 = v.get(48);
    t184 = (t183 + thickness);
    t185 = (t172 - t180);
    t186 = (t181 * t181);
    t187 = (t182 * t182);
    t188 = (t184 * t184);
    t189 = (t187 + t186);
    t190 = (t185 * t185);
    t191 = (t189 + t190);
    t192 = !(t188 > t191);
    if t192 {
    } else {
        t193 = sqrt(t191);
        t194 = (t193 + 0.0010000000474974513_f32);
        t195 = (t181 / t194);
        t196 = (t182 / t194);
        t197 = (t185 / t194);
        t198 = v.get(48);
        t199 = -(t185);
        t200 = -(t181);
        t201 = -(t182);
        t202 = (t200 * t198);
        t203 = (t201 * t198);
        t204 = (t199 * t198);
        t205 = (t195 * thickness);
        t206 = (t196 * thickness);
        t207 = (t202 - t205);
        t208 = v.get(36);
        t209 = (t195 * t208);
        t210 = (t203 - t206);
        t211 = v.get(40);
        t212 = (t197 * thickness);
        t213 = (t207 + t181);
        t214 = (t210 + t182);
        t215 = (t211 * t196);
        t216 = (t204 - t212);
        t217 = (t215 + t209);
        t218 = v.get(44);
        t219 = (t216 + t185);
        t220 = (t218 * t197);
        t221 = (t217 + t220);
        t222 = (t195 * t213);
        t223 = -(t221);
        t224 = (t196 * t214);
        t225 = (t224 + t222);
        t226 = (t197 * t219);
        t227 = (t225 + t226);
        t228 = -(t227);
        t229 = !(t228 > 0.0_f32);
        if t229 {
        } else {
            t230 = !(t223 > 0.0_f32);
            if t230 {
            } else {
                t231 = (t228 * t195);
                t232 = (t228 * t196);
                t233 = v.get(4);
                t234 = (t231 + t233);
                t235 = (t228 * t197);
                t236 = (t195 * t223);
                v.set(4, t234);
                t237 = v.get(8);
                t238 = (t237 + t232);
                t239 = (t196 * t223);
                t240 = (t197 * t223);
                v.set(8, t238);
                t241 = v.get(12);
                t242 = (t241 + t235);
                v.set(12, t242);
                t243 = v.get(36);
                t244 = v.get(40);
                t245 = (t239 + t244);
                t246 = v.get(44);
                t247 = (t240 + t246);
                t248 = (t243 + t236);
                v.set(40, t245);
                v.set(44, t247);
                v.set(36, t248);
            }
        }
    }
}
pub fn plane(v: &mut ObjectRecord, origin: V3, direction: V3, thickness: f32) {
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
    let mut t260: bool = false;
    let mut t265: f32 = 0.0;
    let mut t269: f32 = 0.0;
    let mut t270: f32 = 0.0;
    let mut t271: f32 = 0.0;
    let mut t272: f32 = 0.0;
    let mut t273: f32 = 0.0;
    let mut t274: f32 = 0.0;
    let mut t275: bool = false;
    let mut t261: f32 = 0.0;
    let mut t262: f32 = 0.0;
    let mut t263: f32 = 0.0;
    let mut t276: f32 = 0.0;
    let mut t277: bool = false;
    let mut t278: f32 = 0.0;
    let mut t279: f32 = 0.0;
    let mut t280: f32 = 0.0;
    let mut t281: f32 = 0.0;
    let mut t282: f32 = 0.0;
    let mut t283: f32 = 0.0;
    let mut t284: f32 = 0.0;
    let mut t288: f32 = 0.0;
    let mut t289: f32 = 0.0;
    let mut t290: f32 = 0.0;
    let mut t291: f32 = 0.0;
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
    let mut t311: f32 = 0.0;
    let mut t312: f32 = 0.0;
    let mut t313: f32 = 0.0;
    let mut t314: f32 = 0.0;
    let mut t318: bool = false;
    let mut t319: bool = false;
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
    t249 = v.get(8);
    t250 = (t249 - origin[1]);
    t251 = v.get(4);
    t252 = (t251 - origin[0]);
    t253 = v.get(12);
    t254 = (t253 - origin[2]);
    t255 = (direction[1] * t250);
    t256 = (direction[0] * t252);
    t257 = (t255 + t256);
    t258 = (direction[2] * t254);
    t259 = (t257 + t258);
    t260 = !(0.0_f32 > t259);
    if t260 {
    } else {
        t261 = -(direction[0]);
        t262 = -(direction[1]);
        t263 = -(direction[2]);
    }
    t265 = if t260 { direction[1] } else { t262 };
    t269 = if t260 { direction[1] } else { t262 };
    t270 = if t260 { direction[0] } else { t261 };
    t271 = if t260 { direction[2] } else { t263 };
    t272 = v.get(48);
    t273 = -(thickness);
    t274 = (t273 - t272);
    t275 = !(t259 > t274);
    if t275 {
    } else {
        t276 = (t272 + thickness);
        t277 = !(t276 > t259);
        if t277 {
        } else {
            t278 = v.get(48);
            t279 = -(t269);
            t280 = (t269 * thickness);
            t281 = -(t270);
            t282 = (t279 * t278);
            t283 = (t281 * t278);
            t284 = -(t271);
            t288 = (t271 * thickness);
            t289 = (t282 - t280);
            t290 = (t284 * t278);
            t291 = (t270 * thickness);
            t292 = (t289 + t250);
            t293 = (t290 - t288);
            t294 = v.get(40);
            t295 = (t283 - t291);
            t296 = (t294 * t265);
            t297 = v.get(36);
            t298 = (t297 * t270);
            t299 = (t295 + t252);
            t300 = (t293 + t254);
            t301 = (t296 + t298);
            t302 = (t265 * t292);
            t303 = v.get(44);
            t304 = (t303 * t271);
            t305 = (t301 + t304);
            t306 = (t270 * t299);
            t307 = -(t305);
            t311 = (t302 + t306);
            t312 = (t271 * t300);
            t313 = (t311 + t312);
            t314 = -(t313);
            t318 = !(t314 > 0.0_f32);
            if t318 {
            } else {
                t319 = !(t307 > 0.0_f32);
                if t319 {
                } else {
                    t320 = v.get(4);
                    t321 = (t314 * t270);
                    t322 = (t314 * t265);
                    t323 = (t320 + t321);
                    t324 = (t314 * t271);
                    v.set(4, t323);
                    t325 = v.get(8);
                    t326 = (t325 + t322);
                    t327 = (t307 * t265);
                    v.set(8, t326);
                    t328 = v.get(12);
                    t329 = (t328 + t324);
                    v.set(12, t329);
                    t330 = (t307 * t270);
                    t331 = (t307 * t271);
                    t332 = v.get(36);
                    t333 = (t330 + t332);
                    v.set(36, t333);
                    t334 = v.get(40);
                    t335 = (t334 + t327);
                    v.set(40, t335);
                    t336 = v.get(44);
                    t337 = (t336 + t331);
                    v.set(44, t337);
                }
            }
        }
    }
}
fn kind_1(v: &mut ObjectRecord, other: &mut ObjectRecord, scratch: &mut V3) {
    let mut t341: f32 = 0.0;
    let mut t342: f32 = 0.0;
    let mut t343: f32 = 0.0;
    let mut t344: f32 = 0.0;
    let mut t345: f32 = 0.0;
    let mut t346: f32 = 0.0;
    let mut t347: f32 = 0.0;
    let mut t348: f32 = 0.0;
    let mut t349: f32 = 0.0;
    let mut t350: bool = false;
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
    let mut t389: bool = false;
    let mut t404: bool = false;
    let mut t423: f32 = 0.0;
    let mut t424: f32 = 0.0;
    let mut t425: f32 = 0.0;
    let mut t426: f32 = 0.0;
    let mut t427: f32 = 0.0;
    let mut t428: f32 = 0.0;
    let mut t429: f32 = 0.0;
    let mut t430: f32 = 0.0;
    let mut t431: f32 = 0.0;
    let mut t432: f32 = 0.0;
    let mut t433: f32 = 0.0;
    let mut t434: f32 = 0.0;
    let mut t435: f32 = 0.0;
    let mut t436: f32 = 0.0;
    let mut t437: f32 = 0.0;
    let mut t439: f32 = 0.0;
    let mut t440: f32 = 0.0;
    let mut t441: f32 = 0.0;
    let mut t442: f32 = 0.0;
    let mut t443: f32 = 0.0;
    let mut t444: f32 = 0.0;
    let mut t445: f32 = 0.0;
    let mut t446: f32 = 0.0;
    let mut t447: f32 = 0.0;
    let mut t390: bool = false;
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
    let mut t391: bool = false;
    let mut t395: f32 = 0.0;
    let mut t396: f32 = 0.0;
    let mut t397: f32 = 0.0;
    let mut t398: f32 = 0.0;
    let mut t399: f32 = 0.0;
    let mut t400: f32 = 0.0;
    let mut t401: f32 = 0.0;
    let mut t402: f32 = 0.0;
    let mut t403: f32 = 0.0;
    let mut t392: f32 = 0.0;
    let mut t393: f32 = 0.0;
    let mut t394: f32 = 0.0;
    t341 = (v.vec(4)[0] - other.vec(4)[0]);
    t342 = (v.vec(4)[1] - other.vec(4)[1]);
    t343 = (v.vec(4)[2] - other.vec(4)[2]);
    t344 = v.get(48);
    t345 = (t344 + 3.0_f32);
    t346 = (t341 * t341);
    t347 = (t343 * t343);
    t348 = (t345 * t345);
    t349 = (t346 + t347);
    t350 = !(t348 > t349);
    if t350 {
    } else {
        t351 = other.get(16);
        t352 = other.get(20);
        t353 = other.get(24);
        scratch[0] = t351;
        scratch[1] = t352;
        scratch[2] = t353;
        t354 = (t353 * 0.0_f32);
        t355 = (t352 * 0.0_f32);
        t356 = (t351 * 0.0_f32);
        t357 = (t353 - t355);
        t358 = (t355 - t351);
        t359 = (t356 - t354);
        t360 = (t357 * t357);
        t361 = (t359 * t359);
        t362 = (t358 * t358);
        t363 = (t360 + t361);
        t364 = (t363 + t362);
        t365 = sqrt(t364);
        t366 = (t365 + 0.0010000000474974513_f32);
        t367 = (t358 / t366);
        t368 = (t359 / t366);
        t369 = (t357 / t366);
        t370 = (t367 * t352);
        t371 = (t368 * t353);
        t372 = (t369 * t353);
        t373 = (t370 - t371);
        t374 = (t367 * t351);
        t375 = (t368 * t351);
        t376 = (t372 - t374);
        t377 = (t369 * t352);
        t378 = (t375 - t377);
        t379 = (t341 * t351);
        t380 = (t342 * t352);
        t381 = (t379 + t380);
        t382 = (t343 * t353);
        t383 = (t381 + t382);
        t384 = (t373 * t341);
        t385 = (t376 * t342);
        t386 = (t384 + t385);
        t387 = (t378 * t343);
        t388 = (t386 + t387);
        t389 = !(t383 > -2.5999999046325684_f32);
        if t389 {
        } else {
            t390 = !(2.5999999046325684_f32 > t383);
            if t390 {
            } else {
                t391 = !(0.800000011920929_f32 > t388);
                if t391 {
                } else {
                    t392 = other.get(4);
                    t393 = other.get(8);
                    t394 = other.get(12);
                    plane(
                        v,
                        [t392, t393, t394],
                        [t369, t368, t367],
                        0.4000000059604645_f32,
                    );
                }
                t395 = (t376 * 0.800000011920929_f32);
                t396 = other.get(4);
                t397 = (t373 * 0.800000011920929_f32);
                t398 = (t378 * 0.800000011920929_f32);
                t399 = other.get(8);
                t400 = (t396 + t397);
                t401 = other.get(12);
                t402 = (t399 + t395);
                t403 = (t401 + t398);
                line(
                    v,
                    [t400, t402, t403],
                    [t351, t352, t353],
                    0.4000000059604645_f32,
                );
            }
        }
        t404 = !(0.800000011920929_f32 > t388);
        if t404 {
        } else {
            t405 = (t351 * 2.5999999046325684_f32);
            t406 = (t352 * 2.5999999046325684_f32);
            t407 = (t353 * 2.5999999046325684_f32);
            t408 = other.get(4);
            t409 = (t408 + t405);
            t410 = other.get(8);
            t411 = (t410 + t406);
            t412 = other.get(12);
            t413 = (t412 + t407);
            line(
                v,
                [t409, t411, t413],
                [t373, t376, t378],
                0.4000000059604645_f32,
            );
            t414 = other.get(4);
            t415 = other.get(8);
            t416 = other.get(12);
            t417 = (t414 - t405);
            t418 = (t415 - t406);
            t419 = (t416 - t407);
            line(
                v,
                [t417, t418, t419],
                [t373, t376, t378],
                0.4000000059604645_f32,
            );
        }
        t423 = other.get(4);
        t424 = (t351 * 2.5999999046325684_f32);
        t425 = (t353 * 2.5999999046325684_f32);
        t426 = (t352 * 2.5999999046325684_f32);
        t427 = (t373 * 0.800000011920929_f32);
        t428 = (t376 * 0.800000011920929_f32);
        t429 = (t378 * 0.800000011920929_f32);
        t430 = (t423 + t427);
        t431 = other.get(12);
        t432 = other.get(8);
        t433 = (t431 + t429);
        t434 = (t432 + t428);
        t435 = (t430 + t424);
        t436 = (t433 + t425);
        t437 = (t434 + t426);
        point(v, [t435, t437, t436], 0.4000000059604645_f32, 1.0_f32);
        t439 = other.get(4);
        t440 = other.get(8);
        t441 = other.get(12);
        t442 = (t439 + t427);
        t443 = (t440 + t428);
        t444 = (t441 + t429);
        t445 = (t442 - t424);
        t446 = (t443 - t426);
        t447 = (t444 - t425);
        point(v, [t445, t446, t447], 0.4000000059604645_f32, 1.0_f32);
    }
}
fn kind_2(v: &mut ObjectRecord, other: &mut ObjectRecord, scratch: &mut V3) {
    let mut t452: f32 = 0.0;
    let mut t453: f32 = 0.0;
    let mut t454: f32 = 0.0;
    let mut t455: f32 = 0.0;
    let mut t456: f32 = 0.0;
    let mut t457: f32 = 0.0;
    let mut t458: f32 = 0.0;
    let mut t459: f32 = 0.0;
    let mut t460: f32 = 0.0;
    let mut t461: bool = false;
    let mut t462: f32 = 0.0;
    let mut t463: f32 = 0.0;
    let mut t464: f32 = 0.0;
    let mut t465: f32 = 0.0;
    let mut t466: f32 = 0.0;
    let mut t467: f32 = 0.0;
    let mut t468: f32 = 0.0;
    let mut t469: f32 = 0.0;
    let mut t470: f32 = 0.0;
    let mut t471: f32 = 0.0;
    let mut t472: f32 = 0.0;
    let mut t473: f32 = 0.0;
    let mut t474: f32 = 0.0;
    let mut t475: f32 = 0.0;
    let mut t476: f32 = 0.0;
    let mut t477: f32 = 0.0;
    let mut t478: f32 = 0.0;
    let mut t479: f32 = 0.0;
    let mut t480: f32 = 0.0;
    let mut t481: f32 = 0.0;
    let mut t482: f32 = 0.0;
    let mut t483: f32 = 0.0;
    let mut t484: f32 = 0.0;
    let mut t485: f32 = 0.0;
    let mut t486: f32 = 0.0;
    let mut t487: f32 = 0.0;
    let mut t488: f32 = 0.0;
    let mut t489: f32 = 0.0;
    let mut t490: f32 = 0.0;
    let mut t491: f32 = 0.0;
    let mut t492: f32 = 0.0;
    let mut t493: f32 = 0.0;
    let mut t494: f32 = 0.0;
    let mut t495: f32 = 0.0;
    let mut t496: f32 = 0.0;
    let mut t497: f32 = 0.0;
    let mut t498: f32 = 0.0;
    let mut t499: f32 = 0.0;
    let mut t500: bool = false;
    let mut t534: bool = false;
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
    let mut t603: f32 = 0.0;
    let mut t604: f32 = 0.0;
    let mut t605: f32 = 0.0;
    let mut t606: f32 = 0.0;
    let mut t607: f32 = 0.0;
    let mut t608: f32 = 0.0;
    let mut t609: f32 = 0.0;
    let mut t610: f32 = 0.0;
    let mut t611: f32 = 0.0;
    let mut t612: f32 = 0.0;
    let mut t613: f32 = 0.0;
    let mut t614: f32 = 0.0;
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
    let mut t629: f32 = 0.0;
    let mut t630: f32 = 0.0;
    let mut t631: f32 = 0.0;
    let mut t632: f32 = 0.0;
    let mut t633: f32 = 0.0;
    let mut t634: f32 = 0.0;
    let mut t635: f32 = 0.0;
    let mut t636: f32 = 0.0;
    let mut t637: f32 = 0.0;
    let mut t638: f32 = 0.0;
    let mut t639: f32 = 0.0;
    let mut t640: f32 = 0.0;
    let mut t501: bool = false;
    let mut t535: f32 = 0.0;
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
    let mut t576: f32 = 0.0;
    let mut t502: bool = false;
    let mut t506: f32 = 0.0;
    let mut t507: f32 = 0.0;
    let mut t508: f32 = 0.0;
    let mut t509: f32 = 0.0;
    let mut t510: f32 = 0.0;
    let mut t511: f32 = 0.0;
    let mut t512: f32 = 0.0;
    let mut t513: f32 = 0.0;
    let mut t514: f32 = 0.0;
    let mut t515: f32 = 0.0;
    let mut t516: f32 = 0.0;
    let mut t517: f32 = 0.0;
    let mut t518: f32 = 0.0;
    let mut t519: f32 = 0.0;
    let mut t520: f32 = 0.0;
    let mut t521: f32 = 0.0;
    let mut t522: f32 = 0.0;
    let mut t523: f32 = 0.0;
    let mut t524: f32 = 0.0;
    let mut t525: f32 = 0.0;
    let mut t526: f32 = 0.0;
    let mut t527: f32 = 0.0;
    let mut t528: f32 = 0.0;
    let mut t529: f32 = 0.0;
    let mut t503: f32 = 0.0;
    let mut t504: f32 = 0.0;
    let mut t505: f32 = 0.0;
    t452 = (v.vec(4)[0] - other.vec(4)[0]);
    t453 = (v.vec(4)[1] - other.vec(4)[1]);
    t454 = (v.vec(4)[2] - other.vec(4)[2]);
    t455 = v.get(48);
    t456 = (t455 + 3.0_f32);
    t457 = (t452 * t452);
    t458 = (t454 * t454);
    t459 = (t456 * t456);
    t460 = (t457 + t458);
    t461 = !(t459 > t460);
    if t461 {
    } else {
        t462 = other.get(16);
        t463 = other.get(20);
        t464 = other.get(24);
        scratch[0] = t462;
        scratch[1] = t463;
        t465 = (t463 * 0.0_f32);
        scratch[2] = t464;
        t466 = (t462 * 0.0_f32);
        t467 = (t465 - t462);
        t468 = (t464 - t465);
        t469 = (t464 * 0.0_f32);
        t470 = (t466 - t469);
        t471 = (t467 * t467);
        t472 = (t468 * t468);
        t473 = (t470 * t470);
        t474 = (t472 + t473);
        t475 = (t474 + t471);
        t476 = sqrt(t475);
        t477 = (t476 + 0.0010000000474974513_f32);
        t478 = (t470 / t477);
        t479 = (t468 / t477);
        t480 = (t467 / t477);
        t481 = (t478 * t462);
        t482 = (t479 * t463);
        t483 = (t479 * t464);
        t484 = (t481 - t482);
        t485 = (t480 * t463);
        t486 = (t480 * t462);
        t487 = (t483 - t486);
        t488 = (t478 * t464);
        t489 = (t452 * t462);
        t490 = (t485 - t488);
        t491 = (t453 * t463);
        t492 = (t453 * t487);
        t493 = (t489 + t491);
        t494 = (t452 * t490);
        t495 = (t494 + t492);
        t496 = (t454 * t464);
        t497 = (t454 * t484);
        t498 = (t493 + t496);
        t499 = (t495 + t497);
        t500 = !(t498 > -2.5999999046325684_f32);
        if t500 {
        } else {
            t501 = !(2.5999999046325684_f32 > t498);
            if t501 {
            } else {
                t502 = !(0.800000011920929_f32 > t499);
                if t502 {
                } else {
                    t503 = other.get(4);
                    t504 = other.get(8);
                    t505 = other.get(12);
                    plane(
                        v,
                        [t503, t504, t505],
                        [t479, t478, t480],
                        0.800000011920929_f32,
                    );
                }
                t506 = (t490 * 0.800000011920929_f32);
                t507 = (t479 * 0.4000000059604645_f32);
                t508 = (t478 * 0.4000000059604645_f32);
                t509 = (t480 * 0.4000000059604645_f32);
                t510 = (t487 * 0.800000011920929_f32);
                t511 = (t484 * 0.800000011920929_f32);
                t512 = other.get(4);
                t513 = (t506 + t512);
                t514 = other.get(8);
                t515 = (t514 + t510);
                t516 = other.get(12);
                t517 = (t516 + t511);
                t518 = (t513 + t507);
                t519 = (t515 + t508);
                t520 = (t517 + t509);
                line(
                    v,
                    [t518, t519, t520],
                    [t462, t463, t464],
                    0.4000000059604645_f32,
                );
                t521 = other.get(4);
                t522 = other.get(8);
                t523 = other.get(12);
                t524 = (t521 + t506);
                t525 = (t522 + t510);
                t526 = (t523 + t511);
                t527 = (t524 - t507);
                t528 = (t525 - t508);
                t529 = (t526 - t509);
                line(
                    v,
                    [t527, t528, t529],
                    [t462, t463, t464],
                    0.4000000059604645_f32,
                );
            }
        }
        t534 = !(0.800000011920929_f32 > t499);
        if t534 {
        } else {
            t535 = (t462 * 2.5999999046325684_f32);
            t536 = (t479 * 0.4000000059604645_f32);
            t537 = (t478 * 0.4000000059604645_f32);
            t538 = (t480 * 0.4000000059604645_f32);
            t539 = (t463 * 2.5999999046325684_f32);
            t540 = (t464 * 2.5999999046325684_f32);
            t541 = other.get(4);
            t542 = (t541 + t535);
            t543 = other.get(8);
            t544 = (t543 + t539);
            t545 = other.get(12);
            t546 = (t545 + t540);
            t547 = (t542 + t536);
            t548 = (t544 + t537);
            t549 = (t546 + t538);
            line(
                v,
                [t547, t548, t549],
                [t490, t487, t484],
                0.4000000059604645_f32,
            );
            t550 = other.get(4);
            t551 = other.get(8);
            t552 = other.get(12);
            t553 = (t550 - t535);
            t554 = (t551 - t539);
            t555 = (t552 - t540);
            t556 = (t553 + t536);
            t557 = (t554 + t537);
            t558 = (t555 + t538);
            line(
                v,
                [t556, t557, t558],
                [t490, t487, t484],
                0.4000000059604645_f32,
            );
            t559 = other.get(4);
            t560 = other.get(8);
            t561 = other.get(12);
            t562 = (t559 + t535);
            t563 = (t560 + t539);
            t564 = (t561 + t540);
            t565 = (t562 - t536);
            t566 = (t563 - t537);
            t567 = (t564 - t538);
            line(
                v,
                [t565, t566, t567],
                [t490, t487, t484],
                0.4000000059604645_f32,
            );
            t568 = other.get(4);
            t569 = other.get(8);
            t570 = other.get(12);
            t571 = (t568 - t535);
            t572 = (t569 - t539);
            t573 = (t570 - t540);
            t574 = (t571 - t536);
            t575 = (t572 - t537);
            t576 = (t573 - t538);
            line(
                v,
                [t574, t575, t576],
                [t490, t487, t484],
                0.4000000059604645_f32,
            );
        }
        t581 = (t478 * 0.4000000059604645_f32);
        t582 = (t480 * 0.4000000059604645_f32);
        t583 = (t479 * 0.4000000059604645_f32);
        t584 = (t463 * 2.5999999046325684_f32);
        t585 = (t464 * 2.5999999046325684_f32);
        t586 = (t490 * 0.800000011920929_f32);
        t587 = (t462 * 2.5999999046325684_f32);
        t588 = other.get(4);
        t589 = (t487 * 0.800000011920929_f32);
        t590 = (t588 + t586);
        t591 = (t484 * 0.800000011920929_f32);
        t592 = other.get(12);
        t593 = (t590 + t587);
        t594 = other.get(8);
        t595 = (t592 + t591);
        t596 = (t594 + t589);
        t597 = (t593 + t583);
        t598 = (t595 + t585);
        t599 = (t596 + t584);
        t600 = (t598 + t582);
        t601 = (t599 + t581);
        point(v, [t597, t601, t600], 0.4000000059604645_f32, 1.0_f32);
        t603 = other.get(8);
        t604 = other.get(4);
        t605 = (t586 + t604);
        t606 = other.get(12);
        t607 = (t603 + t589);
        t608 = (t606 + t591);
        t609 = (t605 - t587);
        t610 = (t607 - t584);
        t611 = (t608 - t585);
        t612 = (t609 + t583);
        t613 = (t610 + t581);
        t614 = (t611 + t582);
        point(v, [t612, t613, t614], 0.4000000059604645_f32, 1.0_f32);
        t616 = other.get(4);
        t617 = other.get(8);
        t618 = other.get(12);
        t619 = (t616 + t586);
        t620 = (t617 + t589);
        t621 = (t618 + t591);
        t622 = (t619 + t587);
        t623 = (t620 + t584);
        t624 = (t621 + t585);
        t625 = (t622 - t583);
        t626 = (t623 - t581);
        t627 = (t624 - t582);
        point(v, [t625, t626, t627], 0.4000000059604645_f32, 1.0_f32);
        t629 = other.get(8);
        t630 = other.get(12);
        t631 = other.get(4);
        t632 = (t586 + t631);
        t633 = (t629 + t589);
        t634 = (t630 + t591);
        t635 = (t632 - t587);
        t636 = (t633 - t584);
        t637 = (t634 - t585);
        t638 = (t635 - t583);
        t639 = (t636 - t581);
        t640 = (t637 - t582);
        point(v, [t638, t639, t640], 0.4000000059604645_f32, 1.0_f32);
    }
}
fn kind_3(v: &mut ObjectRecord, other: &mut ObjectRecord, scratch: &mut V3) {
    let mut t645: f32 = 0.0;
    let mut t646: f32 = 0.0;
    let mut t647: f32 = 0.0;
    let mut t648: f32 = 0.0;
    let mut t649: f32 = 0.0;
    let mut t650: f32 = 0.0;
    let mut t651: f32 = 0.0;
    let mut t652: f32 = 0.0;
    let mut t653: f32 = 0.0;
    let mut t654: bool = false;
    let mut t655: f32 = 0.0;
    let mut t656: f32 = 0.0;
    let mut t657: f32 = 0.0;
    let mut t658: f32 = 0.0;
    let mut t659: f32 = 0.0;
    let mut t660: f32 = 0.0;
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
    let mut t693: bool = false;
    let mut t727: bool = false;
    let mut t774: f32 = 0.0;
    let mut t775: f32 = 0.0;
    let mut t776: f32 = 0.0;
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
    let mut t790: f32 = 0.0;
    let mut t791: f32 = 0.0;
    let mut t792: f32 = 0.0;
    let mut t793: f32 = 0.0;
    let mut t794: f32 = 0.0;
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
    let mut t694: bool = false;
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
    let mut t763: f32 = 0.0;
    let mut t764: f32 = 0.0;
    let mut t765: f32 = 0.0;
    let mut t766: f32 = 0.0;
    let mut t767: f32 = 0.0;
    let mut t768: f32 = 0.0;
    let mut t769: f32 = 0.0;
    let mut t695: bool = false;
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
    let mut t710: f32 = 0.0;
    let mut t711: f32 = 0.0;
    let mut t712: f32 = 0.0;
    let mut t713: f32 = 0.0;
    let mut t714: f32 = 0.0;
    let mut t715: f32 = 0.0;
    let mut t716: f32 = 0.0;
    let mut t717: f32 = 0.0;
    let mut t718: f32 = 0.0;
    let mut t719: f32 = 0.0;
    let mut t720: f32 = 0.0;
    let mut t721: f32 = 0.0;
    let mut t722: f32 = 0.0;
    let mut t696: f32 = 0.0;
    let mut t697: f32 = 0.0;
    let mut t698: f32 = 0.0;
    t645 = (v.vec(4)[0] - other.vec(4)[0]);
    t646 = (v.vec(4)[1] - other.vec(4)[1]);
    t647 = (v.vec(4)[2] - other.vec(4)[2]);
    t648 = v.get(48);
    t649 = (t648 + 2.0_f32);
    t650 = (t645 * t645);
    t651 = (t647 * t647);
    t652 = (t649 * t649);
    t653 = (t650 + t651);
    t654 = !(t652 > t653);
    if t654 {
    } else {
        t655 = other.get(16);
        t656 = other.get(20);
        t657 = other.get(24);
        scratch[0] = t655;
        scratch[1] = t656;
        t658 = (t656 * 0.0_f32);
        scratch[2] = t657;
        t659 = (t655 * 0.0_f32);
        t660 = (t658 - t655);
        t661 = (t657 - t658);
        t662 = (t657 * 0.0_f32);
        t663 = (t659 - t662);
        t664 = (t660 * t660);
        t665 = (t661 * t661);
        t666 = (t663 * t663);
        t667 = (t665 + t666);
        t668 = (t667 + t664);
        t669 = sqrt(t668);
        t670 = (t669 + 0.0010000000474974513_f32);
        t671 = (t663 / t670);
        t672 = (t661 / t670);
        t673 = (t660 / t670);
        t674 = (t671 * t655);
        t675 = (t672 * t656);
        t676 = (t672 * t657);
        t677 = (t674 - t675);
        t678 = (t673 * t656);
        t679 = (t673 * t655);
        t680 = (t676 - t679);
        t681 = (t671 * t657);
        t682 = (t645 * t655);
        t683 = (t678 - t681);
        t684 = (t646 * t656);
        t685 = (t646 * t680);
        t686 = (t682 + t684);
        t687 = (t645 * t683);
        t688 = (t685 + t687);
        t689 = (t647 * t657);
        t690 = (t647 * t677);
        t691 = (t686 + t689);
        t692 = (t688 + t690);
        t693 = !(t691 > -1.600000023841858_f32);
        if t693 {
        } else {
            t694 = !(1.600000023841858_f32 > t691);
            if t694 {
            } else {
                t695 = !(0.800000011920929_f32 > t692);
                if t695 {
                } else {
                    t696 = other.get(4);
                    t697 = other.get(8);
                    t698 = other.get(12);
                    plane(
                        v,
                        [t696, t697, t698],
                        [t672, t671, t673],
                        0.800000011920929_f32,
                    );
                }
                t699 = (t672 * 0.4000000059604645_f32);
                t700 = (t671 * 0.4000000059604645_f32);
                t701 = (t673 * 0.4000000059604645_f32);
                t702 = (t683 * 0.800000011920929_f32);
                t703 = (t680 * 0.800000011920929_f32);
                t704 = (t677 * 0.800000011920929_f32);
                t705 = other.get(4);
                t706 = (t705 + t702);
                t707 = other.get(8);
                t708 = (t707 + t703);
                t709 = other.get(12);
                t710 = (t709 + t704);
                t711 = (t706 + t699);
                t712 = (t708 + t700);
                t713 = (t710 + t701);
                line(
                    v,
                    [t711, t712, t713],
                    [t655, t656, t657],
                    0.4000000059604645_f32,
                );
                t714 = other.get(4);
                t715 = other.get(8);
                t716 = other.get(12);
                t717 = (t714 + t702);
                t718 = (t715 + t703);
                t719 = (t716 + t704);
                t720 = (t717 - t699);
                t721 = (t718 - t700);
                t722 = (t719 - t701);
                line(
                    v,
                    [t720, t721, t722],
                    [t655, t656, t657],
                    0.4000000059604645_f32,
                );
            }
        }
        t727 = !(0.800000011920929_f32 > t692);
        if t727 {
        } else {
            t728 = (t655 * 1.600000023841858_f32);
            t729 = (t672 * 0.4000000059604645_f32);
            t730 = (t671 * 0.4000000059604645_f32);
            t731 = (t673 * 0.4000000059604645_f32);
            t732 = (t656 * 1.600000023841858_f32);
            t733 = (t657 * 1.600000023841858_f32);
            t734 = other.get(4);
            t735 = (t734 + t728);
            t736 = other.get(8);
            t737 = (t736 + t732);
            t738 = other.get(12);
            t739 = (t738 + t733);
            t740 = (t735 + t729);
            t741 = (t737 + t730);
            t742 = (t739 + t731);
            line(
                v,
                [t740, t741, t742],
                [t683, t680, t677],
                0.4000000059604645_f32,
            );
            t743 = other.get(4);
            t744 = other.get(8);
            t745 = other.get(12);
            t746 = (t743 - t728);
            t747 = (t744 - t732);
            t748 = (t745 - t733);
            t749 = (t746 + t729);
            t750 = (t747 + t730);
            t751 = (t748 + t731);
            line(
                v,
                [t749, t750, t751],
                [t683, t680, t677],
                0.4000000059604645_f32,
            );
            t752 = other.get(8);
            t753 = other.get(4);
            t754 = (t728 + t753);
            t755 = (t752 + t732);
            t756 = other.get(12);
            t757 = (t756 + t733);
            t758 = (t754 - t729);
            t759 = (t755 - t730);
            t760 = (t757 - t731);
            line(
                v,
                [t758, t759, t760],
                [t683, t680, t677],
                0.4000000059604645_f32,
            );
            t761 = other.get(4);
            t762 = other.get(8);
            t763 = other.get(12);
            t764 = (t761 - t728);
            t765 = (t762 - t732);
            t766 = (t763 - t733);
            t767 = (t764 - t729);
            t768 = (t765 - t730);
            t769 = (t766 - t731);
            line(
                v,
                [t767, t768, t769],
                [t683, t680, t677],
                0.4000000059604645_f32,
            );
        }
        t774 = (t671 * 0.4000000059604645_f32);
        t775 = (t673 * 0.4000000059604645_f32);
        t776 = (t672 * 0.4000000059604645_f32);
        t777 = (t656 * 1.600000023841858_f32);
        t778 = (t655 * 1.600000023841858_f32);
        t779 = (t683 * 0.800000011920929_f32);
        t780 = (t657 * 1.600000023841858_f32);
        t781 = other.get(4);
        t782 = (t781 + t779);
        t783 = (t782 + t778);
        t784 = (t680 * 0.800000011920929_f32);
        t785 = (t677 * 0.800000011920929_f32);
        t786 = other.get(12);
        t787 = (t783 + t776);
        t788 = other.get(8);
        t789 = (t786 + t785);
        t790 = (t788 + t784);
        t791 = (t789 + t780);
        t792 = (t790 + t777);
        t793 = (t791 + t775);
        t794 = (t792 + t774);
        point(v, [t787, t794, t793], 0.4000000059604645_f32, 1.0_f32);
        t796 = other.get(8);
        t797 = other.get(4);
        t798 = (t779 + t797);
        t799 = other.get(12);
        t800 = (t796 + t784);
        t801 = (t799 + t785);
        t802 = (t798 - t778);
        t803 = (t800 - t777);
        t804 = (t801 - t780);
        t805 = (t802 + t776);
        t806 = (t803 + t774);
        t807 = (t804 + t775);
        point(v, [t805, t806, t807], 0.4000000059604645_f32, 1.0_f32);
        t809 = other.get(8);
        t810 = other.get(4);
        t811 = (t779 + t810);
        t812 = other.get(12);
        t813 = (t809 + t784);
        t814 = (t812 + t785);
        t815 = (t811 + t778);
        t816 = (t813 + t777);
        t817 = (t814 + t780);
        t818 = (t815 - t776);
        t819 = (t816 - t774);
        t820 = (t817 - t775);
        point(v, [t818, t819, t820], 0.4000000059604645_f32, 1.0_f32);
        t822 = other.get(8);
        t823 = other.get(4);
        t824 = (t779 + t823);
        t825 = (t822 + t784);
        t826 = other.get(12);
        t827 = (t826 + t785);
        t828 = (t824 - t778);
        t829 = (t825 - t777);
        t830 = (t827 - t780);
        t831 = (t828 - t776);
        t832 = (t829 - t774);
        t833 = (t830 - t775);
        point(v, [t831, t832, t833], 0.4000000059604645_f32, 1.0_f32);
    }
}
fn kind_4(v: &mut ObjectRecord, other: &mut ObjectRecord, scratch: &mut V3) {
    let mut t838: f32 = 0.0;
    let mut t839: f32 = 0.0;
    let mut t840: f32 = 0.0;
    let mut t841: f32 = 0.0;
    let mut t842: f32 = 0.0;
    let mut t843: f32 = 0.0;
    let mut t844: f32 = 0.0;
    let mut t845: f32 = 0.0;
    let mut t846: f32 = 0.0;
    let mut t847: bool = false;
    let mut t848: f32 = 0.0;
    let mut t849: f32 = 0.0;
    let mut t850: f32 = 0.0;
    let mut t851: f32 = 0.0;
    let mut t852: bool = false;
    let mut t856: f32 = 0.0;
    let mut t857: f32 = 0.0;
    let mut t858: f32 = 0.0;
    let mut t859: f32 = 0.0;
    let mut t860: f32 = 0.0;
    let mut t861: f32 = 0.0;
    let mut t853: f32 = 0.0;
    let mut t854: f32 = 0.0;
    let mut t855: f32 = 0.0;
    t838 = (v.vec(4)[0] - other.vec(4)[0]);
    t839 = (v.vec(4)[1] - other.vec(4)[1]);
    t840 = (v.vec(4)[2] - other.vec(4)[2]);
    t841 = v.get(48);
    t842 = (t841 + 4.0_f32);
    t843 = (t840 * t840);
    t844 = (t838 * t838);
    t845 = (t842 * t842);
    t846 = (t844 + t843);
    t847 = !(t845 > t846);
    if t847 {
    } else {
        t848 = (t838 * 0.0_f32);
        t849 = (t840 * 0.0_f32);
        t850 = (t848 + t839);
        t851 = (t850 + t849);
        t852 = !(12.0_f32 > t851);
        if t852 {
        } else {
            t853 = other.get(4);
            t854 = other.get(8);
            t855 = other.get(12);
            line(
                v,
                [t853, t854, t855],
                [0.0_f32, 1.0_f32, 0.0_f32],
                0.30000001192092896_f32,
            );
        }
        t856 = other.get(8);
        t857 = (t856 + 12.0_f32);
        t858 = other.get(12);
        t859 = other.get(4);
        t860 = (t858 + 0.0_f32);
        t861 = (t859 + 0.0_f32);
        point(v, [t861, t857, t860], 4.0_f32, 1.0_f32);
    }
}
fn kind_5(v: &mut ObjectRecord, other: &mut ObjectRecord, scratch: &mut V3) {
    let mut t866: f32 = 0.0;
    let mut t867: f32 = 0.0;
    let mut t868: f32 = 0.0;
    let mut t869: f32 = 0.0;
    let mut t870: f32 = 0.0;
    let mut t871: f32 = 0.0;
    let mut t872: f32 = 0.0;
    let mut t873: f32 = 0.0;
    let mut t874: f32 = 0.0;
    let mut t875: bool = false;
    let mut t876: f32 = 0.0;
    let mut t877: f32 = 0.0;
    let mut t878: f32 = 0.0;
    let mut t879: f32 = 0.0;
    let mut t880: bool = false;
    let mut t884: f32 = 0.0;
    let mut t885: f32 = 0.0;
    let mut t886: f32 = 0.0;
    let mut t887: f32 = 0.0;
    let mut t888: f32 = 0.0;
    let mut t889: f32 = 0.0;
    let mut t881: f32 = 0.0;
    let mut t882: f32 = 0.0;
    let mut t883: f32 = 0.0;
    t866 = (v.vec(4)[0] - other.vec(4)[0]);
    t867 = (v.vec(4)[1] - other.vec(4)[1]);
    t868 = (v.vec(4)[2] - other.vec(4)[2]);
    t869 = v.get(48);
    t870 = (t869 + 4.0_f32);
    t871 = (t868 * t868);
    t872 = (t866 * t866);
    t873 = (t870 * t870);
    t874 = (t872 + t871);
    t875 = !(t873 > t874);
    if t875 {
    } else {
        t876 = (t866 * 0.0_f32);
        t877 = (t868 * 0.0_f32);
        t878 = (t876 + t867);
        t879 = (t878 + t877);
        t880 = !(10.0_f32 > t879);
        if t880 {
        } else {
            t881 = other.get(4);
            t882 = other.get(8);
            t883 = other.get(12);
            line(
                v,
                [t881, t882, t883],
                [0.0_f32, 1.0_f32, 0.0_f32],
                0.30000001192092896_f32,
            );
        }
        t884 = other.get(8);
        t885 = (t884 + 10.0_f32);
        t886 = other.get(12);
        t887 = other.get(4);
        t888 = (t886 + 0.0_f32);
        t889 = (t887 + 0.0_f32);
        point(v, [t889, t885, t888], 4.0_f32, 1.0_f32);
    }
}
fn kind_6(v: &mut ObjectRecord, other: &mut ObjectRecord, scratch: &mut V3) {
    let mut t894: f32 = 0.0;
    let mut t896: f32 = 0.0;
    let mut t897: f32 = 0.0;
    let mut t898: f32 = 0.0;
    let mut t899: f32 = 0.0;
    let mut t900: f32 = 0.0;
    let mut t901: f32 = 0.0;
    let mut t902: f32 = 0.0;
    let mut t903: bool = false;
    let mut t904: f32 = 0.0;
    let mut t905: f32 = 0.0;
    let mut t906: f32 = 0.0;
    let mut t907: f32 = 0.0;
    let mut t908: f32 = 0.0;
    let mut t909: f32 = 0.0;
    t894 = (v.vec(4)[0] - other.vec(4)[0]);
    t896 = (v.vec(4)[2] - other.vec(4)[2]);
    t897 = v.get(48);
    t898 = (t897 + 2.5_f32);
    t899 = (t894 * t894);
    t900 = (t896 * t896);
    t901 = (t898 * t898);
    t902 = (t899 + t900);
    t903 = !(t901 > t902);
    if t903 {
    } else {
        t904 = other.get(8);
        t905 = (t904 + 0.5_f32);
        t906 = other.get(12);
        t907 = other.get(4);
        t908 = (t906 + 0.0_f32);
        t909 = (t907 + 0.0_f32);
        point(v, [t909, t905, t908], 3.0_f32, 1.0_f32);
    }
}
fn kind_7(v: &mut ObjectRecord, other: &mut ObjectRecord, scratch: &mut V3) {
    let mut t914: f32 = 0.0;
    let mut t915: f32 = 0.0;
    let mut t916: f32 = 0.0;
    let mut t917: f32 = 0.0;
    let mut t918: f32 = 0.0;
    let mut t919: f32 = 0.0;
    let mut t920: f32 = 0.0;
    let mut t921: f32 = 0.0;
    let mut t922: f32 = 0.0;
    let mut t923: bool = false;
    let mut t924: f32 = 0.0;
    let mut t925: f32 = 0.0;
    let mut t926: f32 = 0.0;
    let mut t927: f32 = 0.0;
    let mut t928: bool = false;
    let mut t932: f32 = 0.0;
    let mut t933: f32 = 0.0;
    let mut t934: f32 = 0.0;
    let mut t935: f32 = 0.0;
    let mut t936: f32 = 0.0;
    let mut t937: f32 = 0.0;
    let mut t929: f32 = 0.0;
    let mut t930: f32 = 0.0;
    let mut t931: f32 = 0.0;
    t914 = (v.vec(4)[0] - other.vec(4)[0]);
    t915 = (v.vec(4)[1] - other.vec(4)[1]);
    t916 = (v.vec(4)[2] - other.vec(4)[2]);
    t917 = v.get(48);
    t918 = (t917 + 0.15000000596046448_f32);
    t919 = (t914 * t914);
    t920 = (t916 * t916);
    t921 = (t918 * t918);
    t922 = (t919 + t920);
    t923 = !(t921 > t922);
    if t923 {
    } else {
        t924 = (t914 * 0.0_f32);
        t925 = (t916 * 0.0_f32);
        t926 = (t924 + t915);
        t927 = (t926 + t925);
        t928 = !(5.0_f32 > t927);
        if t928 {
        } else {
            t929 = other.get(4);
            t930 = other.get(8);
            t931 = other.get(12);
            line(
                v,
                [t929, t930, t931],
                [0.0_f32, 1.0_f32, 0.0_f32],
                0.15000000596046448_f32,
            );
        }
        t932 = other.get(8);
        t933 = other.get(12);
        t934 = (t932 + 5.0_f32);
        t935 = other.get(4);
        t936 = (t933 + 0.0_f32);
        t937 = (t935 + 0.0_f32);
        point(v, [t937, t934, t936], 0.15000000596046448_f32, 1.5_f32);
    }
}
fn kind_8(v: &mut ObjectRecord, other: &mut ObjectRecord, scratch: &mut V3) {
    let mut t942: f32 = 0.0;
    let mut t943: f32 = 0.0;
    let mut t944: f32 = 0.0;
    let mut t945: f32 = 0.0;
    let mut t946: f32 = 0.0;
    let mut t947: f32 = 0.0;
    let mut t948: f32 = 0.0;
    let mut t949: f32 = 0.0;
    let mut t950: f32 = 0.0;
    let mut t951: bool = false;
    let mut t952: f32 = 0.0;
    let mut t953: f32 = 0.0;
    let mut t954: f32 = 0.0;
    let mut t955: f32 = 0.0;
    let mut t956: bool = false;
    let mut t960: f32 = 0.0;
    let mut t961: f32 = 0.0;
    let mut t962: f32 = 0.0;
    let mut t963: f32 = 0.0;
    let mut t964: f32 = 0.0;
    let mut t965: f32 = 0.0;
    let mut t957: f32 = 0.0;
    let mut t958: f32 = 0.0;
    let mut t959: f32 = 0.0;
    t942 = (v.vec(4)[0] - other.vec(4)[0]);
    t943 = (v.vec(4)[1] - other.vec(4)[1]);
    t944 = (v.vec(4)[2] - other.vec(4)[2]);
    t945 = v.get(48);
    t946 = (t945 + 0.15000000596046448_f32);
    t947 = (t942 * t942);
    t948 = (t944 * t944);
    t949 = (t946 * t946);
    t950 = (t947 + t948);
    t951 = !(t949 > t950);
    if t951 {
    } else {
        t952 = (t942 * 0.0_f32);
        t953 = (t944 * 0.0_f32);
        t954 = (t952 + t943);
        t955 = (t954 + t953);
        t956 = !(5.0_f32 > t955);
        if t956 {
        } else {
            t957 = other.get(4);
            t958 = other.get(8);
            t959 = other.get(12);
            line(
                v,
                [t957, t958, t959],
                [0.0_f32, 1.0_f32, 0.0_f32],
                0.15000000596046448_f32,
            );
        }
        t960 = other.get(8);
        t961 = other.get(12);
        t962 = (t960 + 5.0_f32);
        t963 = other.get(4);
        t964 = (t961 + 0.0_f32);
        t965 = (t963 + 0.0_f32);
        point(v, [t965, t962, t964], 0.15000000596046448_f32, 1.5_f32);
    }
}
fn kind_9(v: &mut ObjectRecord, other: &mut ObjectRecord, scratch: &mut V3) {
    let mut t970: f32 = 0.0;
    let mut t972: f32 = 0.0;
    let mut t973: f32 = 0.0;
    let mut t974: f32 = 0.0;
    let mut t975: f32 = 0.0;
    let mut t976: f32 = 0.0;
    let mut t977: f32 = 0.0;
    let mut t978: f32 = 0.0;
    let mut t979: bool = false;
    let mut t980: f32 = 0.0;
    let mut t981: f32 = 0.0;
    let mut t982: f32 = 0.0;
    let mut t983: f32 = 0.0;
    let mut t984: f32 = 0.0;
    let mut t985: f32 = 0.0;
    t970 = (v.vec(4)[0] - other.vec(4)[0]);
    t972 = (v.vec(4)[2] - other.vec(4)[2]);
    t973 = v.get(48);
    t974 = (t973 + 1.5_f32);
    t975 = (t970 * t970);
    t976 = (t972 * t972);
    t977 = (t974 * t974);
    t978 = (t975 + t976);
    t979 = !(t977 > t978);
    if t979 {
    } else {
        t980 = other.get(8);
        t981 = other.get(12);
        t982 = other.get(4);
        t983 = (t981 - 0.0_f32);
        t984 = (t980 - 0.800000011920929_f32);
        t985 = (t982 - 0.0_f32);
        point(v, [t985, t984, t983], 1.5_f32, 1.0_f32);
    }
}
fn kind_10(v: &mut ObjectRecord, other: &mut ObjectRecord, scratch: &mut V3) {
    let mut t990: f32 = 0.0;
    let mut t992: f32 = 0.0;
    let mut t993: f32 = 0.0;
    let mut t994: f32 = 0.0;
    let mut t995: f32 = 0.0;
    let mut t996: f32 = 0.0;
    let mut t997: f32 = 0.0;
    let mut t998: f32 = 0.0;
    let mut t999: bool = false;
    let mut t1000: f32 = 0.0;
    let mut t1001: f32 = 0.0;
    let mut t1002: f32 = 0.0;
    t990 = (v.vec(4)[0] - other.vec(4)[0]);
    t992 = (v.vec(4)[2] - other.vec(4)[2]);
    t993 = v.get(48);
    t994 = (t993 + 0.699999988079071_f32);
    t995 = (t990 * t990);
    t996 = (t992 * t992);
    t997 = (t994 * t994);
    t998 = (t995 + t996);
    t999 = !(t997 > t998);
    if t999 {
    } else {
        t1000 = other.get(4);
        t1001 = other.get(8);
        t1002 = other.get(12);
        point(v, [t1000, t1001, t1002], 0.699999988079071_f32, 1.0_f32);
    }
}
fn kind_11(v: &mut ObjectRecord, other: &mut ObjectRecord, scratch: &mut V3) {
    let mut t1007: f32 = 0.0;
    let mut t1008: f32 = 0.0;
    let mut t1009: f32 = 0.0;
    let mut t1010: f32 = 0.0;
    let mut t1011: f32 = 0.0;
    let mut t1012: f32 = 0.0;
    let mut t1013: f32 = 0.0;
    let mut t1014: f32 = 0.0;
    let mut t1015: f32 = 0.0;
    let mut t1016: bool = false;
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
    let mut t1046: f32 = 0.0;
    let mut t1047: f32 = 0.0;
    let mut t1048: f32 = 0.0;
    let mut t1049: f32 = 0.0;
    let mut t1050: f32 = 0.0;
    let mut t1051: f32 = 0.0;
    let mut t1052: f32 = 0.0;
    let mut t1053: f32 = 0.0;
    let mut t1054: f32 = 0.0;
    let mut t1055: f32 = 0.0;
    let mut t1056: f32 = 0.0;
    let mut t1057: f32 = 0.0;
    let mut t1058: f32 = 0.0;
    let mut t1059: f32 = 0.0;
    let mut t1060: bool = false;
    let mut t1117: bool = false;
    let mut t1173: f32 = 0.0;
    let mut t1174: f32 = 0.0;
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
    let mut t1061: bool = false;
    let mut t1066: bool = false;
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
    let mut t1118: bool = false;
    let mut t1135: bool = false;
    let mut t1062: bool = false;
    let mut t1067: bool = false;
    let mut t1119: bool = false;
    let mut t1136: bool = false;
    let mut t1153: bool = false;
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
    let mut t1172: f32 = 0.0;
    let mut t1063: f32 = 0.0;
    let mut t1064: f32 = 0.0;
    let mut t1065: f32 = 0.0;
    let mut t1068: f32 = 0.0;
    let mut t1069: f32 = 0.0;
    let mut t1070: f32 = 0.0;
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
    let mut t1137: bool = false;
    let mut t1154: bool = false;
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
    let mut t1155: f32 = 0.0;
    let mut t1156: f32 = 0.0;
    let mut t1157: f32 = 0.0;
    t1007 = (v.vec(4)[0] - other.vec(4)[0]);
    t1008 = (v.vec(4)[1] - other.vec(4)[1]);
    t1009 = (v.vec(4)[2] - other.vec(4)[2]);
    t1010 = v.get(48);
    t1011 = (t1010 + 2.25_f32);
    t1012 = (t1007 * t1007);
    t1013 = (t1009 * t1009);
    t1014 = (t1011 * t1011);
    t1015 = (t1012 + t1013);
    t1016 = !(t1014 > t1015);
    if t1016 {
    } else {
        t1017 = other.get(16);
        t1018 = other.get(20);
        t1019 = other.get(24);
        scratch[0] = t1017;
        scratch[1] = t1018;
        t1020 = (t1018 * 0.0_f32);
        scratch[2] = t1019;
        t1021 = (t1017 * 0.0_f32);
        t1022 = (t1020 - t1017);
        t1023 = (t1019 - t1020);
        t1024 = (t1019 * 0.0_f32);
        t1025 = (t1021 - t1024);
        t1026 = (t1022 * t1022);
        t1027 = (t1023 * t1023);
        t1028 = (t1025 * t1025);
        t1029 = (t1027 + t1028);
        t1030 = (t1029 + t1026);
        t1031 = sqrt(t1030);
        t1032 = (t1031 + 0.0010000000474974513_f32);
        t1033 = (t1025 / t1032);
        t1034 = (t1023 / t1032);
        t1035 = (t1022 / t1032);
        t1036 = (t1033 * t1017);
        t1037 = (t1034 * t1018);
        t1038 = (t1034 * t1019);
        t1039 = (t1036 - t1037);
        t1040 = (t1035 * t1017);
        t1041 = (t1035 * t1018);
        t1042 = (t1038 - t1040);
        t1043 = (t1008 * t1033);
        t1044 = (t1033 * t1019);
        t1045 = (t1041 - t1044);
        t1046 = (t1007 * t1034);
        t1047 = (t1043 + t1046);
        t1048 = (t1009 * t1035);
        t1049 = (t1047 + t1048);
        t1050 = (t1007 * t1017);
        t1051 = (t1008 * t1018);
        t1052 = (t1050 + t1051);
        t1053 = (t1009 * t1019);
        t1054 = (t1007 * t1045);
        t1055 = (t1052 + t1053);
        t1056 = (t1008 * t1042);
        t1057 = (t1054 + t1056);
        t1058 = (t1009 * t1039);
        t1059 = (t1057 + t1058);
        t1060 = !(3.5999999046325684_f32 > t1059);
        if t1060 {
        } else {
            t1061 = !(t1049 > -1.5_f32);
            if t1061 {
            } else {
                t1062 = !(1.5_f32 > t1049);
                if t1062 {
                } else {
                    t1063 = other.get(4);
                    t1064 = other.get(8);
                    t1065 = other.get(12);
                    plane(v, [t1063, t1064, t1065], [t1017, t1018, t1019], 1.5_f32);
                }
            }
            t1066 = !(t1055 > -1.5_f32);
            if t1066 {
            } else {
                t1067 = !(1.5_f32 > t1055);
                if t1067 {
                } else {
                    t1068 = other.get(4);
                    t1069 = other.get(8);
                    t1070 = other.get(12);
                    plane(v, [t1068, t1069, t1070], [t1034, t1033, t1035], 1.5_f32);
                }
            }
            t1071 = (t1034 * 1.5_f32);
            t1072 = (t1033 * 1.5_f32);
            t1073 = (t1018 * 1.5_f32);
            t1074 = (t1019 * 1.5_f32);
            t1075 = (t1035 * 1.5_f32);
            t1076 = (t1017 * 1.5_f32);
            t1077 = other.get(4);
            t1078 = (t1071 + t1077);
            t1079 = other.get(8);
            t1080 = (t1079 + t1072);
            t1081 = other.get(12);
            t1082 = (t1081 + t1075);
            t1083 = (t1078 + t1076);
            t1084 = (t1080 + t1073);
            t1085 = (t1082 + t1074);
            line(v, [t1083, t1084, t1085], [t1045, t1042, t1039], 0.0_f32);
            t1086 = other.get(4);
            t1087 = other.get(8);
            t1088 = other.get(12);
            t1089 = (t1086 - t1071);
            t1090 = (t1087 - t1072);
            t1091 = (t1088 - t1075);
            t1092 = (t1089 + t1076);
            t1093 = (t1090 + t1073);
            t1094 = (t1091 + t1074);
            line(v, [t1092, t1093, t1094], [t1045, t1042, t1039], 0.0_f32);
            t1095 = other.get(4);
            t1096 = (t1095 + t1071);
            t1097 = other.get(8);
            t1098 = other.get(12);
            t1099 = (t1097 + t1072);
            t1100 = (t1098 + t1075);
            t1101 = (t1096 - t1076);
            t1102 = (t1099 - t1073);
            t1103 = (t1100 - t1074);
            line(v, [t1101, t1102, t1103], [t1045, t1042, t1039], 0.0_f32);
            t1104 = other.get(4);
            t1105 = other.get(8);
            t1106 = other.get(12);
            t1107 = (t1104 - t1071);
            t1108 = (t1105 - t1072);
            t1109 = (t1106 - t1075);
            t1110 = (t1107 - t1076);
            t1111 = (t1108 - t1073);
            t1112 = (t1109 - t1074);
            line(v, [t1110, t1111, t1112], [t1045, t1042, t1039], 0.0_f32);
        }
        t1117 = !(t1049 > -1.5_f32);
        if t1117 {
            t1118 = !(t1055 > -1.5_f32);
            if t1118 {
            } else {
                t1119 = !(1.5_f32 > t1055);
                if t1119 {
                } else {
                    t1120 = (t1034 * 1.5_f32);
                    t1121 = other.get(4);
                    t1122 = (t1045 * 3.5999999046325684_f32);
                    t1123 = (t1033 * 1.5_f32);
                    t1124 = (t1035 * 1.5_f32);
                    t1125 = (t1121 + t1122);
                    t1126 = other.get(12);
                    t1127 = (t1042 * 3.5999999046325684_f32);
                    t1128 = (t1039 * 3.5999999046325684_f32);
                    t1129 = (t1125 + t1120);
                    t1130 = other.get(8);
                    t1131 = (t1130 + t1127);
                    t1132 = (t1126 + t1128);
                    t1133 = (t1131 + t1123);
                    t1134 = (t1132 + t1124);
                    line(v, [t1129, t1133, t1134], [t1017, t1018, t1019], 0.0_f32);
                }
            }
        } else {
            t1135 = !(1.5_f32 > t1049);
            if t1135 {
                t1136 = !(t1055 > -1.5_f32);
                if t1136 {
                } else {
                    t1137 = !(1.5_f32 > t1055);
                    if t1137 {
                    } else {
                        t1138 = (t1034 * 1.5_f32);
                        t1139 = other.get(4);
                        t1140 = (t1045 * 3.5999999046325684_f32);
                        t1141 = (t1033 * 1.5_f32);
                        t1142 = (t1035 * 1.5_f32);
                        t1143 = (t1139 + t1140);
                        t1144 = other.get(12);
                        t1145 = (t1042 * 3.5999999046325684_f32);
                        t1146 = (t1039 * 3.5999999046325684_f32);
                        t1147 = (t1143 + t1138);
                        t1148 = other.get(8);
                        t1149 = (t1148 + t1145);
                        t1150 = (t1144 + t1146);
                        t1151 = (t1149 + t1141);
                        t1152 = (t1150 + t1142);
                        line(v, [t1147, t1151, t1152], [t1017, t1018, t1019], 0.0_f32);
                    }
                }
            } else {
                t1153 = !(t1055 > -1.5_f32);
                if t1153 {
                } else {
                    t1154 = !(1.5_f32 > t1055);
                    if t1154 {
                    } else {
                        t1155 = other.get(4);
                        t1156 = other.get(8);
                        t1157 = other.get(12);
                        plane(
                            v,
                            [t1155, t1156, t1157],
                            [t1045, t1042, t1039],
                            3.5999999046325684_f32,
                        );
                    }
                }
                t1158 = (t1045 * 3.5999999046325684_f32);
                t1159 = (t1042 * 3.5999999046325684_f32);
                t1160 = other.get(4);
                t1161 = (t1158 + t1160);
                t1162 = (t1017 * 1.5_f32);
                t1163 = (t1018 * 1.5_f32);
                t1164 = (t1019 * 1.5_f32);
                t1165 = (t1161 + t1162);
                t1166 = (t1039 * 3.5999999046325684_f32);
                t1167 = other.get(8);
                t1168 = (t1167 + t1159);
                t1169 = other.get(12);
                t1170 = (t1169 + t1166);
                t1171 = (t1168 + t1163);
                t1172 = (t1170 + t1164);
                line(v, [t1165, t1171, t1172], [t1034, t1033, t1035], 0.0_f32);
            }
        }
        t1173 = (t1018 * 1.5_f32);
        t1174 = (t1033 * 1.5_f32);
        t1175 = (t1017 * 1.5_f32);
        t1176 = (t1035 * 1.5_f32);
        t1177 = (t1034 * 1.5_f32);
        t1178 = (t1019 * 1.5_f32);
        t1179 = (t1045 * 3.5999999046325684_f32);
        t1180 = (t1042 * 3.5999999046325684_f32);
        t1181 = (t1039 * 3.5999999046325684_f32);
        t1182 = other.get(4);
        t1183 = (t1179 + t1182);
        t1184 = other.get(8);
        t1185 = (t1184 + t1180);
        t1186 = other.get(12);
        t1187 = (t1186 + t1181);
        t1188 = (t1183 + t1177);
        t1189 = (t1185 + t1174);
        t1190 = (t1187 + t1176);
        t1191 = (t1188 + t1175);
        t1192 = (t1189 + t1173);
        t1193 = (t1190 + t1178);
        point(v, [t1191, t1192, t1193], 0.0_f32, 1.0_f32);
        t1195 = other.get(4);
        t1196 = other.get(8);
        t1197 = other.get(12);
        t1198 = (t1195 + t1179);
        t1199 = (t1196 + t1180);
        t1200 = (t1197 + t1181);
        t1201 = (t1198 - t1177);
        t1202 = (t1199 - t1174);
        t1203 = (t1200 - t1176);
        t1204 = (t1201 + t1175);
        t1205 = (t1202 + t1173);
        t1206 = (t1203 + t1178);
        point(v, [t1204, t1205, t1206], 0.0_f32, 1.0_f32);
        t1208 = other.get(8);
        t1209 = other.get(12);
        t1210 = other.get(4);
        t1211 = (t1179 + t1210);
        t1212 = (t1208 + t1180);
        t1213 = (t1209 + t1181);
        t1214 = (t1211 + t1177);
        t1215 = (t1212 + t1174);
        t1216 = (t1213 + t1176);
        t1217 = (t1214 - t1175);
        t1218 = (t1215 - t1173);
        t1219 = (t1216 - t1178);
        point(v, [t1217, t1218, t1219], 0.0_f32, 1.0_f32);
        t1221 = other.get(4);
        t1222 = other.get(8);
        t1223 = other.get(12);
        t1224 = (t1221 + t1179);
        t1225 = (t1222 + t1180);
        t1226 = (t1223 + t1181);
        t1227 = (t1224 - t1177);
        t1228 = (t1225 - t1174);
        t1229 = (t1226 - t1176);
        t1230 = (t1227 - t1175);
        t1231 = (t1228 - t1173);
        t1232 = (t1229 - t1178);
        point(v, [t1230, t1231, t1232], 0.0_f32, 1.0_f32);
    }
}
fn kind_12(v: &mut ObjectRecord, other: &mut ObjectRecord, scratch: &mut V3) {
    let mut t1237: f32 = 0.0;
    let mut t1238: f32 = 0.0;
    let mut t1239: f32 = 0.0;
    let mut t1240: f32 = 0.0;
    let mut t1241: f32 = 0.0;
    let mut t1242: f32 = 0.0;
    let mut t1243: f32 = 0.0;
    let mut t1244: f32 = 0.0;
    let mut t1245: f32 = 0.0;
    let mut t1246: bool = false;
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
    let mut t1262: f32 = 0.0;
    let mut t1263: f32 = 0.0;
    let mut t1264: f32 = 0.0;
    let mut t1265: f32 = 0.0;
    let mut t1266: f32 = 0.0;
    let mut t1267: f32 = 0.0;
    let mut t1268: f32 = 0.0;
    let mut t1269: f32 = 0.0;
    let mut t1270: f32 = 0.0;
    let mut t1271: f32 = 0.0;
    let mut t1272: f32 = 0.0;
    let mut t1273: f32 = 0.0;
    let mut t1274: f32 = 0.0;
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
    let mut t1290: bool = false;
    let mut t1465: bool = false;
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
    let mut t1492: bool = false;
    let mut t1527: bool = false;
    let mut t1615: f32 = 0.0;
    let mut t1616: f32 = 0.0;
    let mut t1617: f32 = 0.0;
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
    let mut t1690: f32 = 0.0;
    let mut t1691: f32 = 0.0;
    let mut t1692: f32 = 0.0;
    let mut t1693: f32 = 0.0;
    let mut t1695: f32 = 0.0;
    let mut t1696: f32 = 0.0;
    let mut t1697: f32 = 0.0;
    let mut t1698: f32 = 0.0;
    let mut t1699: f32 = 0.0;
    let mut t1700: f32 = 0.0;
    let mut t1701: f32 = 0.0;
    let mut t1702: f32 = 0.0;
    let mut t1703: f32 = 0.0;
    let mut t1704: f32 = 0.0;
    let mut t1705: f32 = 0.0;
    let mut t1706: f32 = 0.0;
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
    let mut t1727: f32 = 0.0;
    let mut t1728: f32 = 0.0;
    let mut t1729: f32 = 0.0;
    let mut t1730: f32 = 0.0;
    let mut t1731: f32 = 0.0;
    let mut t1732: f32 = 0.0;
    let mut t1733: f32 = 0.0;
    let mut t1734: f32 = 0.0;
    let mut t1735: f32 = 0.0;
    let mut t1736: f32 = 0.0;
    let mut t1737: f32 = 0.0;
    let mut t1738: f32 = 0.0;
    let mut t1291: bool = false;
    let mut t1466: bool = false;
    let mut t1493: bool = false;
    let mut t1528: bool = false;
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
    let mut t1588: f32 = 0.0;
    let mut t1589: f32 = 0.0;
    let mut t1590: f32 = 0.0;
    let mut t1591: f32 = 0.0;
    let mut t1592: f32 = 0.0;
    let mut t1593: f32 = 0.0;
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
    let mut t1292: bool = false;
    let mut t1378: f32 = 0.0;
    let mut t1379: f32 = 0.0;
    let mut t1380: f32 = 0.0;
    let mut t1381: f32 = 0.0;
    let mut t1382: f32 = 0.0;
    let mut t1383: f32 = 0.0;
    let mut t1384: f32 = 0.0;
    let mut t1385: f32 = 0.0;
    let mut t1386: f32 = 0.0;
    let mut t1387: bool = false;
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
    let mut t1423: f32 = 0.0;
    let mut t1424: f32 = 0.0;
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
    let mut t1451: bool = false;
    let mut t1467: f32 = 0.0;
    let mut t1468: f32 = 0.0;
    let mut t1469: f32 = 0.0;
    let mut t1470: f32 = 0.0;
    let mut t1471: f32 = 0.0;
    let mut t1472: f32 = 0.0;
    let mut t1473: f32 = 0.0;
    let mut t1474: f32 = 0.0;
    let mut t1475: f32 = 0.0;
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
    let mut t1529: bool = false;
    let mut t1293: f32 = 0.0;
    let mut t1294: f32 = 0.0;
    let mut t1295: f32 = 0.0;
    let mut t1296: f32 = 0.0;
    let mut t1297: f32 = 0.0;
    let mut t1298: f32 = 0.0;
    let mut t1299: f32 = 0.0;
    let mut t1300: f32 = 0.0;
    let mut t1301: f32 = 0.0;
    let mut t1302: bool = false;
    let mut t1319: f32 = 0.0;
    let mut t1320: f32 = 0.0;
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
    let mut t1366: bool = false;
    let mut t1388: bool = false;
    let mut t1452: f32 = 0.0;
    let mut t1453: f32 = 0.0;
    let mut t1454: f32 = 0.0;
    let mut t1530: f32 = 0.0;
    let mut t1531: f32 = 0.0;
    let mut t1532: f32 = 0.0;
    let mut t1533: f32 = 0.0;
    let mut t1534: f32 = 0.0;
    let mut t1535: f32 = 0.0;
    let mut t1303: bool = false;
    let mut t1367: f32 = 0.0;
    let mut t1368: f32 = 0.0;
    let mut t1369: f32 = 0.0;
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
    let mut t1315: f32 = 0.0;
    let mut t1316: f32 = 0.0;
    let mut t1317: f32 = 0.0;
    let mut t1318: f32 = 0.0;
    t1237 = (v.vec(4)[0] - other.vec(4)[0]);
    t1238 = (v.vec(4)[1] - other.vec(4)[1]);
    t1239 = (v.vec(4)[2] - other.vec(4)[2]);
    t1240 = v.get(48);
    t1241 = (t1240 + 6.5_f32);
    t1242 = (t1237 * t1237);
    t1243 = (t1239 * t1239);
    t1244 = (t1241 * t1241);
    t1245 = (t1242 + t1243);
    t1246 = !(t1244 > t1245);
    if t1246 {
    } else {
        t1247 = other.get(16);
        t1248 = other.get(20);
        t1249 = other.get(24);
        scratch[0] = t1247;
        scratch[1] = t1248;
        t1250 = (t1248 * 0.0_f32);
        scratch[2] = t1249;
        t1251 = (t1247 * 0.0_f32);
        t1252 = (t1250 - t1247);
        t1253 = (t1249 - t1250);
        t1254 = (t1249 * 0.0_f32);
        t1255 = (t1251 - t1254);
        t1256 = (t1252 * t1252);
        t1257 = (t1253 * t1253);
        t1258 = (t1255 * t1255);
        t1259 = (t1257 + t1258);
        t1260 = (t1259 + t1256);
        t1261 = sqrt(t1260);
        t1262 = (t1261 + 0.0010000000474974513_f32);
        t1263 = (t1253 / t1262);
        t1264 = (t1255 / t1262);
        t1265 = (t1252 / t1262);
        t1266 = (t1263 * t1248);
        t1267 = (t1264 * t1247);
        t1268 = (t1267 - t1266);
        t1269 = (t1265 * t1248);
        t1270 = (t1265 * t1247);
        t1271 = (t1263 * t1249);
        t1272 = (t1271 - t1270);
        t1273 = (t1264 * t1249);
        t1274 = (t1269 - t1273);
        t1275 = (t1238 * t1264);
        t1276 = (t1237 * t1263);
        t1277 = (t1275 + t1276);
        t1278 = (t1239 * t1265);
        t1279 = (t1277 + t1278);
        t1280 = (t1237 * t1247);
        t1281 = (t1237 * t1274);
        t1282 = (t1238 * t1248);
        t1283 = (t1280 + t1282);
        t1284 = (t1239 * t1249);
        t1285 = (t1283 + t1284);
        t1286 = (t1238 * t1272);
        t1287 = (t1286 + t1281);
        t1288 = (t1239 * t1268);
        t1289 = (t1287 + t1288);
        t1290 = (-4.0_f32 > t1285);
        if t1290 {
        } else {
            t1291 = !(-1.0_f32 > t1285);
            if t1291 {
                t1292 = !(2.0_f32 > t1285);
                if t1292 {
                } else {
                    t1293 = (t1272 * 0.8320500254631042_f32);
                    t1294 = (t1247 * 0.5547000169754028_f32);
                    t1295 = (t1249 * 0.5547000169754028_f32);
                    t1296 = (t1248 * 0.5547000169754028_f32);
                    t1297 = (t1274 * 0.8320500254631042_f32);
                    t1298 = (t1268 * 0.8320500254631042_f32);
                    t1299 = (t1297 + t1294);
                    t1300 = (t1293 + t1296);
                    t1301 = (t1298 + t1295);
                    t1302 = !(5.0_f32 > t1279);
                    if t1302 {
                    } else {
                        t1303 = !(t1279 > -5.0_f32);
                        if t1303 {
                        } else {
                            t1304 = (t1268 * 5.0_f32);
                            t1305 = (t1272 * 5.0_f32);
                            t1306 = (t1274 * 5.0_f32);
                            t1307 = other.get(8);
                            t1308 = (t1307 + t1305);
                            t1309 = other.get(12);
                            t1310 = other.get(4);
                            t1311 = (t1306 + t1310);
                            t1312 = (t1309 + t1304);
                            t1313 = (t1308 - t1248);
                            t1314 = (t1311 - t1247);
                            t1315 = (t1312 - t1249);
                            t1316 = (t1313 - t1300);
                            t1317 = (t1314 - t1299);
                            t1318 = (t1315 - t1301);
                            plane(v, [t1317, t1316, t1318], [t1299, t1300, t1301], 1.0_f32);
                        }
                    }
                    t1319 = (t1272 * 2.0_f32);
                    t1320 = (t1268 * 2.0_f32);
                    t1321 = (t1274 * 2.0_f32);
                    t1322 = (t1247 * 3.0_f32);
                    t1323 = (t1249 * 3.0_f32);
                    t1324 = (t1248 * 3.0_f32);
                    t1325 = (t1322 - t1321);
                    t1326 = (t1323 - t1320);
                    t1327 = (t1324 - t1319);
                    t1328 = (t1274 * 5.0_f32);
                    t1329 = (t1268 * 5.0_f32);
                    t1330 = (t1272 * 5.0_f32);
                    t1331 = (t1263 * 5.0_f32);
                    t1332 = (t1264 * 5.0_f32);
                    t1333 = (t1265 * 5.0_f32);
                    t1334 = other.get(4);
                    t1335 = (t1334 + t1328);
                    t1336 = other.get(8);
                    t1337 = (t1336 + t1330);
                    t1338 = other.get(12);
                    t1339 = (t1338 + t1329);
                    t1340 = (t1331 + t1335);
                    t1341 = (t1332 + t1337);
                    t1342 = (t1333 + t1339);
                    t1343 = (t1340 - t1247);
                    t1344 = (t1341 - t1248);
                    t1345 = (t1342 - t1249);
                    line(v, [t1343, t1344, t1345], [t1325, t1327, t1326], 0.0_f32);
                    t1346 = (t1322 - t1321);
                    t1347 = (t1324 - t1319);
                    t1348 = (t1323 - t1320);
                    t1349 = other.get(4);
                    t1350 = other.get(8);
                    t1351 = other.get(12);
                    t1352 = (t1349 + t1328);
                    t1353 = (t1350 + t1330);
                    t1354 = (t1351 + t1329);
                    t1355 = (t1352 - t1331);
                    t1356 = (t1353 - t1332);
                    t1357 = (t1354 - t1333);
                    t1358 = (t1355 - t1247);
                    t1359 = (t1356 - t1248);
                    t1360 = (t1357 - t1249);
                    line(v, [t1358, t1359, t1360], [t1346, t1347, t1348], 0.0_f32);
                    t1361 = (t1289 - 5.0_f32);
                    t1362 = (t1285 + 1.0_f32);
                    t1363 = (t1361 * 3.0_f32);
                    t1364 = (t1362 * 2.0_f32);
                    t1365 = (t1363 + t1364);
                    t1366 = !(0.0_f32 > t1365);
                    if t1366 {
                    } else {
                        t1367 = other.get(4);
                        t1368 = other.get(8);
                        t1369 = other.get(12);
                        plane(v, [t1367, t1368, t1369], [t1263, t1264, t1265], 5.0_f32);
                    }
                }
            } else {
                t1378 = (t1272 * 0.8320500254631042_f32);
                t1379 = (t1247 * 0.5547000169754028_f32);
                t1380 = (t1249 * 0.5547000169754028_f32);
                t1381 = (t1248 * 0.5547000169754028_f32);
                t1382 = (t1274 * 0.8320500254631042_f32);
                t1383 = (t1268 * 0.8320500254631042_f32);
                t1384 = (t1382 - t1379);
                t1385 = (t1378 - t1381);
                t1386 = (t1383 - t1380);
                t1387 = !(5.0_f32 > t1279);
                if t1387 {
                } else {
                    t1388 = !(t1279 > -5.0_f32);
                    if t1388 {
                    } else {
                        t1389 = (t1268 * 5.0_f32);
                        t1390 = (t1272 * 5.0_f32);
                        t1391 = (t1274 * 5.0_f32);
                        t1392 = other.get(8);
                        t1393 = (t1392 + t1390);
                        t1394 = other.get(12);
                        t1395 = other.get(4);
                        t1396 = (t1391 + t1395);
                        t1397 = (t1394 + t1389);
                        t1398 = (t1393 - t1248);
                        t1399 = (t1396 - t1247);
                        t1400 = (t1397 - t1249);
                        t1401 = (t1398 - t1385);
                        t1402 = (t1399 - t1384);
                        t1403 = (t1400 - t1386);
                        plane(v, [t1402, t1401, t1403], [t1384, t1385, t1386], 1.0_f32);
                    }
                }
                t1404 = (t1274 * 2.0_f32);
                t1405 = (t1272 * 2.0_f32);
                t1406 = (t1268 * 2.0_f32);
                t1407 = (t1247 * 3.0_f32);
                t1408 = (t1248 * 3.0_f32);
                t1409 = (t1249 * 3.0_f32);
                t1410 = (t1407 + t1404);
                t1411 = (t1408 + t1405);
                t1412 = (t1409 + t1406);
                t1413 = (t1274 * 5.0_f32);
                t1414 = (t1272 * 5.0_f32);
                t1415 = (t1264 * 5.0_f32);
                t1416 = (t1265 * 5.0_f32);
                t1417 = (t1268 * 5.0_f32);
                t1418 = (t1263 * 5.0_f32);
                t1419 = other.get(4);
                t1420 = (t1419 + t1413);
                t1421 = other.get(8);
                t1422 = (t1421 + t1414);
                t1423 = other.get(12);
                t1424 = (t1423 + t1417);
                t1425 = (t1420 + t1418);
                t1426 = (t1422 + t1415);
                t1427 = (t1424 + t1416);
                t1428 = (t1425 - t1247);
                t1429 = (t1426 - t1248);
                t1430 = (t1427 - t1249);
                line(v, [t1428, t1429, t1430], [t1410, t1411, t1412], 0.0_f32);
                t1431 = (t1407 + t1404);
                t1432 = (t1408 + t1405);
                t1433 = (t1409 + t1406);
                t1434 = other.get(4);
                t1435 = (t1413 + t1434);
                t1436 = other.get(8);
                t1437 = other.get(12);
                t1438 = (t1436 + t1414);
                t1439 = (t1437 + t1417);
                t1440 = (t1435 - t1418);
                t1441 = (t1438 - t1415);
                t1442 = (t1439 - t1416);
                t1443 = (t1440 - t1247);
                t1444 = (t1441 - t1248);
                t1445 = (t1442 - t1249);
                line(v, [t1443, t1444, t1445], [t1431, t1432, t1433], 0.0_f32);
                t1446 = (t1289 - 5.0_f32);
                t1447 = (t1285 + 1.0_f32);
                t1448 = (t1446 * 3.0_f32);
                t1449 = (t1447 * 2.0_f32);
                t1450 = (t1448 - t1449);
                t1451 = !(0.0_f32 > t1450);
                if t1451 {
                } else {
                    t1452 = other.get(4);
                    t1453 = other.get(8);
                    t1454 = other.get(12);
                    plane(v, [t1452, t1453, t1454], [t1263, t1264, t1265], 5.0_f32);
                }
            }
        }
        t1465 = !(2.5_f32 > t1285);
        if t1465 {
        } else {
            t1466 = !(t1285 > -1.0_f32);
            if t1466 {
            } else {
                t1467 = other.get(8);
                t1468 = (t1272 * 2.5_f32);
                t1469 = (t1274 * 2.5_f32);
                t1470 = (t1268 * 2.5_f32);
                t1471 = (t1467 + t1468);
                t1472 = other.get(12);
                t1473 = other.get(4);
                t1474 = (t1469 + t1473);
                t1475 = (t1472 + t1470);
                line(v, [t1474, t1471, t1475], [t1247, t1248, t1249], 1.5_f32);
            }
        }
        t1476 = other.get(4);
        t1477 = (t1247 * 2.5_f32);
        t1478 = (t1249 * 2.5_f32);
        t1479 = (t1248 * 2.5_f32);
        t1480 = (t1476 + t1477);
        t1481 = other.get(12);
        t1482 = (t1274 * 2.5_f32);
        t1483 = (t1481 + t1478);
        t1484 = (t1268 * 2.5_f32);
        t1485 = (t1272 * 2.5_f32);
        t1486 = (t1480 + t1482);
        t1487 = other.get(8);
        t1488 = (t1483 + t1484);
        t1489 = (t1487 + t1479);
        t1490 = (t1489 + t1485);
        point(v, [t1486, t1490, t1488], 1.5_f32, 1.0_f32);
        t1492 = !(5.0_f32 > t1279);
        if t1492 {
        } else {
            t1493 = !(t1279 > -5.0_f32);
            if t1493 {
            } else {
                t1494 = (t1274 * 3.0_f32);
                t1495 = (t1247 * 4.0_f32);
                t1496 = (t1248 * 4.0_f32);
                t1497 = (t1249 * 4.0_f32);
                t1498 = (t1272 * 3.0_f32);
                t1499 = (t1268 * 3.0_f32);
                t1500 = other.get(4);
                t1501 = (t1494 + t1500);
                t1502 = other.get(8);
                t1503 = (t1502 + t1498);
                t1504 = other.get(12);
                t1505 = (t1504 + t1499);
                t1506 = (t1501 - t1495);
                t1507 = (t1503 - t1496);
                t1508 = (t1505 - t1497);
                line(v, [t1506, t1507, t1508], [t1263, t1264, t1265], 0.0_f32);
                t1509 = other.get(4);
                t1510 = other.get(8);
                t1511 = (t1509 + t1494);
                t1512 = (t1510 + t1498);
                t1513 = (t1247 * 2.0_f32);
                t1514 = (t1248 * 2.0_f32);
                t1515 = (t1249 * 2.0_f32);
                t1516 = (t1511 + t1513);
                t1517 = other.get(12);
                t1518 = (t1512 + t1514);
                t1519 = (t1517 + t1499);
                t1520 = (t1519 + t1515);
                line(v, [t1516, t1518, t1520], [t1263, t1264, t1265], 0.0_f32);
            }
        }
        t1527 = !(3.0_f32 > t1289);
        if t1527 {
        } else {
            t1528 = !(5.0_f32 > t1279);
            if t1528 {
            } else {
                t1529 = !(t1279 > -5.0_f32);
                if t1529 {
                } else {
                    t1530 = other.get(4);
                    t1531 = other.get(8);
                    t1532 = (t1530 - t1247);
                    t1533 = other.get(12);
                    t1534 = (t1531 - t1248);
                    t1535 = (t1533 - t1249);
                    plane(v, [t1532, t1534, t1535], [t1247, t1248, t1249], 3.0_f32);
                }
            }
            t1542 = other.get(4);
            t1543 = (t1247 * 4.0_f32);
            t1544 = (t1248 * 4.0_f32);
            t1545 = (t1249 * 4.0_f32);
            t1546 = (t1263 * 5.0_f32);
            t1547 = (t1264 * 5.0_f32);
            t1548 = (t1542 + t1546);
            t1549 = other.get(8);
            t1550 = (t1265 * 5.0_f32);
            t1551 = (t1549 + t1547);
            t1552 = other.get(12);
            t1553 = (t1548 - t1543);
            t1554 = (t1552 + t1550);
            t1555 = (t1551 - t1544);
            t1556 = (t1554 - t1545);
            line(v, [t1553, t1555, t1556], [t1274, t1272, t1268], 0.0_f32);
            t1557 = other.get(4);
            t1558 = other.get(8);
            t1559 = other.get(12);
            t1560 = (t1557 - t1546);
            t1561 = (t1558 - t1547);
            t1562 = (t1559 - t1550);
            t1563 = (t1560 - t1543);
            t1564 = (t1561 - t1544);
            t1565 = (t1562 - t1545);
            line(v, [t1563, t1564, t1565], [t1274, t1272, t1268], 0.0_f32);
            t1566 = (t1247 * 2.0_f32);
            t1567 = other.get(4);
            t1568 = other.get(8);
            t1569 = (t1567 + t1546);
            t1570 = (t1568 + t1547);
            t1571 = (t1248 * 2.0_f32);
            t1572 = (t1249 * 2.0_f32);
            t1573 = other.get(12);
            t1574 = (t1569 + t1566);
            t1575 = (t1573 + t1550);
            t1576 = (t1570 + t1571);
            t1577 = (t1575 + t1572);
            line(v, [t1574, t1576, t1577], [t1274, t1272, t1268], 0.0_f32);
            t1578 = other.get(4);
            t1579 = other.get(8);
            t1580 = other.get(12);
            t1581 = (t1578 - t1546);
            t1582 = (t1579 - t1547);
            t1583 = (t1580 - t1550);
            t1584 = (t1581 + t1566);
            t1585 = (t1582 + t1571);
            t1586 = (t1583 + t1572);
            line(v, [t1584, t1585, t1586], [t1274, t1272, t1268], 0.0_f32);
            t1587 = (t1263 * 1.2999999523162842_f32);
            t1588 = (t1247 * 3.799999952316284_f32);
            t1589 = (t1248 * 3.799999952316284_f32);
            t1590 = (t1249 * 3.799999952316284_f32);
            t1591 = (t1264 * 1.2999999523162842_f32);
            t1592 = (t1265 * 1.2999999523162842_f32);
            t1593 = other.get(4);
            t1594 = (t1587 + t1593);
            t1595 = other.get(8);
            t1596 = (t1595 + t1591);
            t1597 = other.get(12);
            t1598 = (t1594 + t1588);
            t1599 = (t1597 + t1592);
            t1600 = (t1596 + t1589);
            t1601 = (t1599 + t1590);
            line(
                v,
                [t1598, t1600, t1601],
                [t1274, t1272, t1268],
                0.20000000298023224_f32,
            );
            t1602 = other.get(4);
            t1603 = other.get(8);
            t1604 = other.get(12);
            t1605 = (t1602 - t1587);
            t1606 = (t1603 - t1591);
            t1607 = (t1604 - t1592);
            t1608 = (t1605 + t1588);
            t1609 = (t1606 + t1589);
            t1610 = (t1607 + t1590);
            line(
                v,
                [t1608, t1609, t1610],
                [t1274, t1272, t1268],
                0.20000000298023224_f32,
            );
        }
        t1615 = (t1247 * 4.0_f32);
        t1616 = (t1248 * 4.0_f32);
        t1617 = (t1249 * 4.0_f32);
        t1618 = (t1263 * 5.0_f32);
        t1619 = (t1265 * 5.0_f32);
        t1620 = (t1272 * 3.0_f32);
        t1621 = (t1264 * 5.0_f32);
        t1622 = (t1274 * 3.0_f32);
        t1623 = (t1268 * 3.0_f32);
        t1624 = other.get(4);
        t1625 = (t1624 + t1622);
        t1626 = other.get(8);
        t1627 = (t1626 + t1620);
        t1628 = other.get(12);
        t1629 = (t1628 + t1623);
        t1630 = (t1625 + t1618);
        t1631 = (t1627 + t1621);
        t1632 = (t1629 + t1619);
        t1633 = (t1630 - t1615);
        t1634 = (t1631 - t1616);
        t1635 = (t1632 - t1617);
        point(v, [t1633, t1634, t1635], 0.0_f32, 1.0_f32);
        t1637 = other.get(4);
        t1638 = other.get(8);
        t1639 = other.get(12);
        t1640 = (t1637 + t1622);
        t1641 = (t1638 + t1620);
        t1642 = (t1639 + t1623);
        t1643 = (t1640 - t1618);
        t1644 = (t1641 - t1621);
        t1645 = (t1642 - t1619);
        t1646 = (t1643 - t1615);
        t1647 = (t1644 - t1616);
        t1648 = (t1645 - t1617);
        point(v, [t1646, t1647, t1648], 0.0_f32, 1.0_f32);
        t1650 = (t1247 * 2.0_f32);
        t1651 = (t1248 * 2.0_f32);
        t1652 = other.get(8);
        t1653 = other.get(4);
        t1654 = (t1622 + t1653);
        t1655 = (t1652 + t1620);
        t1656 = (t1249 * 2.0_f32);
        t1657 = other.get(12);
        t1658 = (t1657 + t1623);
        t1659 = (t1654 + t1618);
        t1660 = (t1655 + t1621);
        t1661 = (t1658 + t1619);
        t1662 = (t1659 + t1650);
        t1663 = (t1660 + t1651);
        t1664 = (t1661 + t1656);
        point(v, [t1662, t1663, t1664], 0.0_f32, 1.0_f32);
        t1666 = other.get(4);
        t1667 = other.get(8);
        t1668 = other.get(12);
        t1669 = (t1666 + t1622);
        t1670 = (t1667 + t1620);
        t1671 = (t1668 + t1623);
        t1672 = (t1669 - t1618);
        t1673 = (t1670 - t1621);
        t1674 = (t1671 - t1619);
        t1675 = (t1672 + t1650);
        t1676 = (t1673 + t1651);
        t1677 = (t1674 + t1656);
        point(v, [t1675, t1676, t1677], 0.0_f32, 1.0_f32);
        t1679 = other.get(4);
        t1680 = (t1274 * 5.0_f32);
        t1681 = (t1272 * 5.0_f32);
        t1682 = (t1268 * 5.0_f32);
        t1683 = (t1679 + t1680);
        t1684 = other.get(8);
        t1685 = (t1684 + t1681);
        t1686 = other.get(12);
        t1687 = (t1683 + t1618);
        t1688 = (t1686 + t1682);
        t1689 = (t1685 + t1621);
        t1690 = (t1687 - t1247);
        t1691 = (t1688 + t1619);
        t1692 = (t1689 - t1248);
        t1693 = (t1691 - t1249);
        point(v, [t1690, t1692, t1693], 0.0_f32, 1.0_f32);
        t1695 = other.get(8);
        t1696 = other.get(4);
        t1697 = (t1680 + t1696);
        t1698 = other.get(12);
        t1699 = (t1695 + t1681);
        t1700 = (t1698 + t1682);
        t1701 = (t1697 - t1618);
        t1702 = (t1699 - t1621);
        t1703 = (t1700 - t1619);
        t1704 = (t1701 - t1247);
        t1705 = (t1702 - t1248);
        t1706 = (t1703 - t1249);
        point(v, [t1704, t1705, t1706], 0.0_f32, 1.0_f32);
        t1708 = other.get(4);
        t1709 = (t1708 + t1622);
        t1710 = (t1247 * 3.799999952316284_f32);
        t1711 = (t1248 * 3.799999952316284_f32);
        t1712 = (t1249 * 3.799999952316284_f32);
        t1713 = (t1265 * 1.2999999523162842_f32);
        t1714 = (t1263 * 1.2999999523162842_f32);
        t1715 = (t1264 * 1.2999999523162842_f32);
        t1716 = other.get(8);
        t1717 = (t1709 + t1714);
        t1718 = (t1716 + t1620);
        t1719 = other.get(12);
        t1720 = (t1719 + t1623);
        t1721 = (t1717 + t1710);
        t1722 = (t1718 + t1715);
        t1723 = (t1720 + t1713);
        t1724 = (t1722 + t1711);
        t1725 = (t1723 + t1712);
        point(v, [t1721, t1724, t1725], 0.20000000298023224_f32, 1.0_f32);
        t1727 = other.get(4);
        t1728 = (t1622 + t1727);
        t1729 = other.get(8);
        t1730 = other.get(12);
        t1731 = (t1729 + t1620);
        t1732 = (t1730 + t1623);
        t1733 = (t1728 - t1714);
        t1734 = (t1731 - t1715);
        t1735 = (t1732 - t1713);
        t1736 = (t1733 + t1710);
        t1737 = (t1734 + t1711);
        t1738 = (t1735 + t1712);
        point(v, [t1736, t1737, t1738], 0.20000000298023224_f32, 1.0_f32);
    }
}
fn kind_13(v: &mut ObjectRecord, other: &mut ObjectRecord, scratch: &mut V3) {
    let mut t1743: f32 = 0.0;
    let mut t1744: f32 = 0.0;
    let mut t1745: f32 = 0.0;
    let mut t1746: f32 = 0.0;
    let mut t1747: f32 = 0.0;
    let mut t1748: f32 = 0.0;
    let mut t1749: f32 = 0.0;
    let mut t1750: f32 = 0.0;
    let mut t1751: f32 = 0.0;
    let mut t1752: bool = false;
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
    let mut t1791: bool = false;
    let mut t1796: bool = false;
    let mut t1801: f32 = 0.0;
    let mut t1802: f32 = 0.0;
    let mut t1803: f32 = 0.0;
    let mut t1804: f32 = 0.0;
    let mut t1805: f32 = 0.0;
    let mut t1806: f32 = 0.0;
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
    let mut t1821: f32 = 0.0;
    let mut t1822: f32 = 0.0;
    let mut t1823: f32 = 0.0;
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
    let mut t1838: f32 = 0.0;
    let mut t1839: f32 = 0.0;
    let mut t1840: f32 = 0.0;
    let mut t1841: f32 = 0.0;
    let mut t1842: f32 = 0.0;
    let mut t1792: bool = false;
    let mut t1797: bool = false;
    let mut t1793: f32 = 0.0;
    let mut t1794: f32 = 0.0;
    let mut t1795: f32 = 0.0;
    let mut t1798: f32 = 0.0;
    let mut t1799: f32 = 0.0;
    let mut t1800: f32 = 0.0;
    t1743 = (v.vec(4)[0] - other.vec(4)[0]);
    t1744 = (v.vec(4)[1] - other.vec(4)[1]);
    t1745 = (v.vec(4)[2] - other.vec(4)[2]);
    t1746 = v.get(48);
    t1747 = (t1746 + 8.5_f32);
    t1748 = (t1743 * t1743);
    t1749 = (t1745 * t1745);
    t1750 = (t1747 * t1747);
    t1751 = (t1748 + t1749);
    t1752 = !(t1750 > t1751);
    if t1752 {
    } else {
        t1753 = other.get(16);
        t1754 = other.get(20);
        t1755 = other.get(24);
        scratch[0] = t1753;
        scratch[1] = t1754;
        t1756 = (t1754 * 0.0_f32);
        scratch[2] = t1755;
        t1757 = (t1753 * 0.0_f32);
        t1758 = (t1756 - t1753);
        t1759 = (t1755 - t1756);
        t1760 = (t1755 * 0.0_f32);
        t1761 = (t1757 - t1760);
        t1762 = (t1758 * t1758);
        t1763 = (t1759 * t1759);
        t1764 = (t1761 * t1761);
        t1765 = (t1763 + t1764);
        t1766 = (t1765 + t1762);
        t1767 = sqrt(t1766);
        t1768 = (t1767 + 0.0010000000474974513_f32);
        t1769 = (t1761 / t1768);
        t1770 = (t1759 / t1768);
        t1771 = (t1758 / t1768);
        t1772 = (t1769 * t1753);
        t1773 = (t1770 * t1754);
        t1774 = (t1770 * t1755);
        t1775 = (t1772 - t1773);
        t1776 = (t1771 * t1753);
        t1777 = (t1774 - t1776);
        t1778 = (t1769 * t1755);
        t1779 = (t1771 * t1754);
        t1780 = (t1779 - t1778);
        t1781 = (t1743 * t1770);
        t1782 = (t1743 * t1753);
        t1783 = (t1744 * t1754);
        t1784 = (t1744 * t1769);
        t1785 = (t1782 + t1783);
        t1786 = (t1784 + t1781);
        t1787 = (t1745 * t1771);
        t1788 = (t1786 + t1787);
        t1789 = (t1745 * t1755);
        t1790 = (t1785 + t1789);
        t1791 = !(t1788 > -6.0_f32);
        if t1791 {
        } else {
            t1792 = !(6.0_f32 > t1788);
            if t1792 {
            } else {
                t1793 = other.get(4);
                t1794 = other.get(8);
                t1795 = other.get(12);
                plane(v, [t1793, t1794, t1795], [t1753, t1754, t1755], 6.0_f32);
            }
        }
        t1796 = !(t1790 > -6.0_f32);
        if t1796 {
        } else {
            t1797 = !(6.0_f32 > t1790);
            if t1797 {
            } else {
                t1798 = other.get(4);
                t1799 = other.get(8);
                t1800 = other.get(12);
                plane(v, [t1798, t1799, t1800], [t1770, t1769, t1771], 6.0_f32);
            }
        }
        t1801 = other.get(4);
        t1802 = (t1770 * 6.0_f32);
        t1803 = (t1769 * 6.0_f32);
        t1804 = (t1771 * 6.0_f32);
        t1805 = (t1801 + t1802);
        t1806 = (t1753 * 6.0_f32);
        t1807 = (t1754 * 6.0_f32);
        t1808 = (t1755 * 6.0_f32);
        t1809 = (t1805 + t1806);
        t1810 = other.get(12);
        t1811 = (t1810 + t1804);
        t1812 = other.get(8);
        t1813 = (t1812 + t1803);
        t1814 = (t1811 + t1808);
        t1815 = (t1813 + t1807);
        line(v, [t1809, t1815, t1814], [t1780, t1777, t1775], 0.0_f32);
        t1816 = other.get(4);
        t1817 = other.get(8);
        t1818 = other.get(12);
        t1819 = (t1816 - t1802);
        t1820 = (t1817 - t1803);
        t1821 = (t1818 - t1804);
        t1822 = (t1819 + t1806);
        t1823 = (t1820 + t1807);
        t1824 = (t1821 + t1808);
        line(v, [t1822, t1823, t1824], [t1780, t1777, t1775], 0.0_f32);
        t1825 = other.get(4);
        t1826 = (t1802 + t1825);
        t1827 = other.get(8);
        t1828 = other.get(12);
        t1829 = (t1827 + t1803);
        t1830 = (t1828 + t1804);
        t1831 = (t1826 - t1806);
        t1832 = (t1829 - t1807);
        t1833 = (t1830 - t1808);
        line(v, [t1831, t1832, t1833], [t1780, t1777, t1775], 0.0_f32);
        t1834 = other.get(4);
        t1835 = other.get(8);
        t1836 = other.get(12);
        t1837 = (t1834 - t1802);
        t1838 = (t1835 - t1803);
        t1839 = (t1836 - t1804);
        t1840 = (t1837 - t1806);
        t1841 = (t1838 - t1807);
        t1842 = (t1839 - t1808);
        line(v, [t1840, t1841, t1842], [t1780, t1777, t1775], 0.0_f32);
    }
}
fn kind_14(v: &mut ObjectRecord, other: &mut ObjectRecord, scratch: &mut V3) {
    let mut t1846: f32 = 0.0;
    let mut t1847: f32 = 0.0;
    let mut t1848: f32 = 0.0;
    let mut t1849: f32 = 0.0;
    let mut t1850: f32 = 0.0;
    let mut t1851: f32 = 0.0;
    let mut t1852: f32 = 0.0;
    let mut t1853: f32 = 0.0;
    let mut t1854: f32 = 0.0;
    let mut t1855: bool = false;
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
    let mut t1899: bool = false;
    let mut t2202: bool = false;
    let mut t2233: bool = false;
    let mut t2264: f32 = 0.0;
    let mut t2265: f32 = 0.0;
    let mut t2266: f32 = 0.0;
    let mut t2267: f32 = 0.0;
    let mut t2268: f32 = 0.0;
    let mut t2269: f32 = 0.0;
    let mut t2270: f32 = 0.0;
    let mut t2271: f32 = 0.0;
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
    let mut t2296: f32 = 0.0;
    let mut t2297: f32 = 0.0;
    let mut t2298: f32 = 0.0;
    let mut t2299: f32 = 0.0;
    let mut t2300: f32 = 0.0;
    let mut t2301: f32 = 0.0;
    let mut t2302: f32 = 0.0;
    let mut t2303: f32 = 0.0;
    let mut t2304: f32 = 0.0;
    let mut t2305: f32 = 0.0;
    let mut t2306: f32 = 0.0;
    let mut t2308: f32 = 0.0;
    let mut t2309: f32 = 0.0;
    let mut t2310: f32 = 0.0;
    let mut t2311: f32 = 0.0;
    let mut t2312: f32 = 0.0;
    let mut t2313: f32 = 0.0;
    let mut t2314: f32 = 0.0;
    let mut t2315: f32 = 0.0;
    let mut t2316: f32 = 0.0;
    let mut t2317: f32 = 0.0;
    let mut t2318: f32 = 0.0;
    let mut t2319: f32 = 0.0;
    let mut t2320: f32 = 0.0;
    let mut t2321: f32 = 0.0;
    let mut t2322: f32 = 0.0;
    let mut t2323: f32 = 0.0;
    let mut t2324: f32 = 0.0;
    let mut t2325: f32 = 0.0;
    let mut t2326: f32 = 0.0;
    let mut t2327: f32 = 0.0;
    let mut t2328: f32 = 0.0;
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
    let mut t1900: bool = false;
    let mut t1965: bool = false;
    let mut t2203: f32 = 0.0;
    let mut t2204: f32 = 0.0;
    let mut t2205: f32 = 0.0;
    let mut t2206: f32 = 0.0;
    let mut t2207: f32 = 0.0;
    let mut t2208: f32 = 0.0;
    let mut t2209: f32 = 0.0;
    let mut t2210: f32 = 0.0;
    let mut t2211: f32 = 0.0;
    let mut t2212: f32 = 0.0;
    let mut t2213: f32 = 0.0;
    let mut t2214: f32 = 0.0;
    let mut t2215: f32 = 0.0;
    let mut t2216: f32 = 0.0;
    let mut t2217: f32 = 0.0;
    let mut t2218: f32 = 0.0;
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
    let mut t2234: f32 = 0.0;
    let mut t2235: f32 = 0.0;
    let mut t2236: f32 = 0.0;
    let mut t2237: f32 = 0.0;
    let mut t2238: f32 = 0.0;
    let mut t2239: f32 = 0.0;
    let mut t2240: f32 = 0.0;
    let mut t2241: f32 = 0.0;
    let mut t2242: f32 = 0.0;
    let mut t2243: f32 = 0.0;
    let mut t2244: f32 = 0.0;
    let mut t2245: f32 = 0.0;
    let mut t2246: f32 = 0.0;
    let mut t2247: f32 = 0.0;
    let mut t2248: f32 = 0.0;
    let mut t2249: f32 = 0.0;
    let mut t2250: f32 = 0.0;
    let mut t2251: f32 = 0.0;
    let mut t2252: f32 = 0.0;
    let mut t2253: f32 = 0.0;
    let mut t2254: f32 = 0.0;
    let mut t2255: f32 = 0.0;
    let mut t2256: f32 = 0.0;
    let mut t2257: f32 = 0.0;
    let mut t2258: f32 = 0.0;
    let mut t2259: f32 = 0.0;
    let mut t2260: f32 = 0.0;
    let mut t2261: f32 = 0.0;
    let mut t2262: f32 = 0.0;
    let mut t2263: f32 = 0.0;
    let mut t1901: bool = false;
    let mut t1966: bool = false;
    let mut t2031: bool = false;
    let mut t2041: bool = false;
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
    let mut t2081: bool = false;
    let mut t1902: f32 = 0.0;
    let mut t1903: f32 = 0.0;
    let mut t1904: bool = false;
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
    let mut t1960: f32 = 0.0;
    let mut t1961: f32 = 0.0;
    let mut t1962: f32 = 0.0;
    let mut t1963: f32 = 0.0;
    let mut t1964: f32 = 0.0;
    let mut t1967: bool = false;
    let mut t2032: f32 = 0.0;
    let mut t2033: f32 = 0.0;
    let mut t2034: f32 = 0.0;
    let mut t2035: f32 = 0.0;
    let mut t2036: f32 = 0.0;
    let mut t2037: f32 = 0.0;
    let mut t2038: f32 = 0.0;
    let mut t2039: f32 = 0.0;
    let mut t2040: f32 = 0.0;
    let mut t2042: f32 = 0.0;
    let mut t2043: f32 = 0.0;
    let mut t2044: f32 = 0.0;
    let mut t2045: f32 = 0.0;
    let mut t2046: f32 = 0.0;
    let mut t2047: f32 = 0.0;
    let mut t2048: f32 = 0.0;
    let mut t2049: f32 = 0.0;
    let mut t2050: f32 = 0.0;
    let mut t2082: bool = false;
    let mut t2113: bool = false;
    let mut t1905: f32 = 0.0;
    let mut t1906: f32 = 0.0;
    let mut t1907: f32 = 0.0;
    let mut t1908: f32 = 0.0;
    let mut t1909: f32 = 0.0;
    let mut t1910: f32 = 0.0;
    let mut t1911: f32 = 0.0;
    let mut t1912: f32 = 0.0;
    let mut t1913: f32 = 0.0;
    let mut t1914: f32 = 0.0;
    let mut t1915: f32 = 0.0;
    let mut t1916: f32 = 0.0;
    let mut t1917: f32 = 0.0;
    let mut t1918: f32 = 0.0;
    let mut t1919: f32 = 0.0;
    let mut t1920: f32 = 0.0;
    let mut t1921: f32 = 0.0;
    let mut t1922: f32 = 0.0;
    let mut t1968: f32 = 0.0;
    let mut t1969: f32 = 0.0;
    let mut t1970: bool = false;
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
    let mut t2114: bool = false;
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
    let mut t2115: f32 = 0.0;
    let mut t2116: f32 = 0.0;
    let mut t2117: bool = false;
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
    t1846 = (v.vec(4)[0] - other.vec(4)[0]);
    t1847 = (v.vec(4)[1] - other.vec(4)[1]);
    t1848 = (v.vec(4)[2] - other.vec(4)[2]);
    t1849 = v.get(48);
    t1850 = (t1849 + 9.5_f32);
    t1851 = (t1846 * t1846);
    t1852 = (t1848 * t1848);
    t1853 = (t1850 * t1850);
    t1854 = (t1851 + t1852);
    t1855 = !(t1853 > t1854);
    if t1855 {
    } else {
        t1856 = other.get(16);
        t1857 = other.get(20);
        t1858 = other.get(24);
        scratch[0] = t1856;
        scratch[1] = t1857;
        scratch[2] = t1858;
        t1859 = (t1857 * 0.0_f32);
        t1860 = (t1856 * 0.0_f32);
        t1861 = (t1858 * 0.0_f32);
        t1862 = (t1858 - t1859);
        t1863 = (t1859 - t1856);
        t1864 = (t1860 - t1861);
        t1865 = (t1862 * t1862);
        t1866 = (t1864 * t1864);
        t1867 = (t1866 + t1865);
        t1868 = (t1863 * t1863);
        t1869 = (t1867 + t1868);
        t1870 = sqrt(t1869);
        t1871 = (t1870 + 0.0010000000474974513_f32);
        t1872 = (t1862 / t1871);
        t1873 = (t1864 / t1871);
        t1874 = (t1863 / t1871);
        t1875 = (t1872 * t1857);
        t1876 = (t1872 * t1858);
        t1877 = (t1874 * t1857);
        t1878 = (t1873 * t1856);
        t1879 = (t1878 - t1875);
        t1880 = (t1874 * t1856);
        t1881 = (t1876 - t1880);
        t1882 = (t1873 * t1858);
        t1883 = (t1877 - t1882);
        t1884 = (t1846 * t1872);
        t1885 = (t1847 * t1873);
        t1886 = (t1846 * t1856);
        t1887 = (t1885 + t1884);
        t1888 = (t1848 * t1874);
        t1889 = (t1887 + t1888);
        t1890 = (t1847 * t1857);
        t1891 = (t1847 * t1881);
        t1892 = (t1886 + t1890);
        t1893 = (t1848 * t1858);
        t1894 = (t1892 + t1893);
        t1895 = (t1846 * t1883);
        t1896 = (t1848 * t1879);
        t1897 = (t1891 + t1895);
        t1898 = (t1897 + t1896);
        t1899 = !(t1889 > -7.800000190734863_f32);
        if t1899 {
            t1900 = !(t1894 > -4.800000190734863_f32);
            if t1900 {
            } else {
                t1901 = !(4.800000190734863_f32 > t1894);
                if t1901 {
                } else {
                    t1902 = (t1894 * 0.46875_f32);
                    t1903 = (t1902 + t1898);
                    t1904 = !(4.25_f32 > t1903);
                    if t1904 {
                    } else {
                        t1905 = (t1872 * 7.800000190734863_f32);
                        t1906 = (t1873 * 7.800000190734863_f32);
                        t1907 = (t1874 * 7.800000190734863_f32);
                        t1908 = other.get(4);
                        t1909 = (t1905 + t1908);
                        t1910 = other.get(8);
                        t1911 = (t1906 + t1910);
                        t1912 = other.get(12);
                        t1913 = (t1907 + t1912);
                        plane(
                            v,
                            [t1909, t1911, t1913],
                            [t1872, t1873, t1874],
                            0.20000000298023224_f32,
                        );
                        t1914 = (t1872 * 7.800000190734863_f32);
                        t1915 = (t1873 * 7.800000190734863_f32);
                        t1916 = (t1874 * 7.800000190734863_f32);
                        t1917 = other.get(4);
                        t1918 = (t1917 - t1914);
                        t1919 = other.get(8);
                        t1920 = (t1919 - t1915);
                        t1921 = other.get(12);
                        t1922 = (t1921 - t1916);
                        plane(
                            v,
                            [t1918, t1920, t1922],
                            [t1872, t1873, t1874],
                            0.20000000298023224_f32,
                        );
                    }
                    t1923 = (t1856 * 2.0_f32);
                    t1924 = (t1857 * 2.0_f32);
                    t1925 = (t1858 * 2.0_f32);
                    t1926 = (t1923 - t1883);
                    t1927 = (t1924 - t1881);
                    t1928 = (t1925 - t1879);
                    t1929 = (t1883 * 4.25_f32);
                    t1930 = (t1881 * 4.25_f32);
                    t1931 = (t1879 * 4.25_f32);
                    t1932 = (t1872 * 7.800000190734863_f32);
                    t1933 = (t1873 * 7.800000190734863_f32);
                    t1934 = (t1874 * 7.800000190734863_f32);
                    t1935 = other.get(4);
                    t1936 = (t1932 + t1935);
                    t1937 = other.get(8);
                    t1938 = (t1933 + t1937);
                    t1939 = other.get(12);
                    t1940 = (t1934 + t1939);
                    t1941 = (t1929 + t1936);
                    t1942 = (t1930 + t1938);
                    t1943 = (t1931 + t1940);
                    line(
                        v,
                        [t1941, t1942, t1943],
                        [t1926, t1927, t1928],
                        0.20000000298023224_f32,
                    );
                    t1944 = (t1856 * 2.0_f32);
                    t1945 = (t1857 * 2.0_f32);
                    t1946 = (t1858 * 2.0_f32);
                    t1947 = (t1944 - t1883);
                    t1948 = (t1945 - t1881);
                    t1949 = (t1946 - t1879);
                    t1950 = (t1883 * 4.25_f32);
                    t1951 = (t1881 * 4.25_f32);
                    t1952 = (t1879 * 4.25_f32);
                    t1953 = (t1872 * 7.800000190734863_f32);
                    t1954 = (t1873 * 7.800000190734863_f32);
                    t1955 = (t1874 * 7.800000190734863_f32);
                    t1956 = other.get(4);
                    t1957 = (t1956 - t1953);
                    t1958 = other.get(8);
                    t1959 = (t1958 - t1954);
                    t1960 = other.get(12);
                    t1961 = (t1960 - t1955);
                    t1962 = (t1950 + t1957);
                    t1963 = (t1951 + t1959);
                    t1964 = (t1952 + t1961);
                    line(
                        v,
                        [t1962, t1963, t1964],
                        [t1947, t1948, t1949],
                        0.20000000298023224_f32,
                    );
                }
            }
        } else {
            t1965 = !(7.800000190734863_f32 > t1889);
            if t1965 {
                t1966 = !(t1894 > -4.800000190734863_f32);
                if t1966 {
                } else {
                    t1967 = !(4.800000190734863_f32 > t1894);
                    if t1967 {
                    } else {
                        t1968 = (t1894 * 0.46875_f32);
                        t1969 = (t1968 + t1898);
                        t1970 = !(4.25_f32 > t1969);
                        if t1970 {
                        } else {
                            t1971 = (t1872 * 7.800000190734863_f32);
                            t1972 = (t1873 * 7.800000190734863_f32);
                            t1973 = (t1874 * 7.800000190734863_f32);
                            t1974 = other.get(4);
                            t1975 = (t1971 + t1974);
                            t1976 = other.get(8);
                            t1977 = (t1972 + t1976);
                            t1978 = other.get(12);
                            t1979 = (t1973 + t1978);
                            plane(
                                v,
                                [t1975, t1977, t1979],
                                [t1872, t1873, t1874],
                                0.20000000298023224_f32,
                            );
                            t1980 = (t1872 * 7.800000190734863_f32);
                            t1981 = (t1873 * 7.800000190734863_f32);
                            t1982 = (t1874 * 7.800000190734863_f32);
                            t1983 = other.get(4);
                            t1984 = (t1983 - t1980);
                            t1985 = other.get(8);
                            t1986 = (t1985 - t1981);
                            t1987 = other.get(12);
                            t1988 = (t1987 - t1982);
                            plane(
                                v,
                                [t1984, t1986, t1988],
                                [t1872, t1873, t1874],
                                0.20000000298023224_f32,
                            );
                        }
                        t1989 = (t1856 * 2.0_f32);
                        t1990 = (t1857 * 2.0_f32);
                        t1991 = (t1858 * 2.0_f32);
                        t1992 = (t1989 - t1883);
                        t1993 = (t1990 - t1881);
                        t1994 = (t1991 - t1879);
                        t1995 = (t1883 * 4.25_f32);
                        t1996 = (t1881 * 4.25_f32);
                        t1997 = (t1879 * 4.25_f32);
                        t1998 = (t1872 * 7.800000190734863_f32);
                        t1999 = (t1873 * 7.800000190734863_f32);
                        t2000 = (t1874 * 7.800000190734863_f32);
                        t2001 = other.get(4);
                        t2002 = (t1998 + t2001);
                        t2003 = other.get(8);
                        t2004 = (t1999 + t2003);
                        t2005 = other.get(12);
                        t2006 = (t2000 + t2005);
                        t2007 = (t1995 + t2002);
                        t2008 = (t1996 + t2004);
                        t2009 = (t1997 + t2006);
                        line(
                            v,
                            [t2007, t2008, t2009],
                            [t1992, t1993, t1994],
                            0.20000000298023224_f32,
                        );
                        t2010 = (t1856 * 2.0_f32);
                        t2011 = (t1857 * 2.0_f32);
                        t2012 = (t1858 * 2.0_f32);
                        t2013 = (t2010 - t1883);
                        t2014 = (t2011 - t1881);
                        t2015 = (t2012 - t1879);
                        t2016 = (t1883 * 4.25_f32);
                        t2017 = (t1881 * 4.25_f32);
                        t2018 = (t1879 * 4.25_f32);
                        t2019 = (t1872 * 7.800000190734863_f32);
                        t2020 = (t1873 * 7.800000190734863_f32);
                        t2021 = (t1874 * 7.800000190734863_f32);
                        t2022 = other.get(4);
                        t2023 = (t2022 - t2019);
                        t2024 = other.get(8);
                        t2025 = (t2024 - t2020);
                        t2026 = other.get(12);
                        t2027 = (t2026 - t2021);
                        t2028 = (t2016 + t2023);
                        t2029 = (t2017 + t2025);
                        t2030 = (t2018 + t2027);
                        line(
                            v,
                            [t2028, t2029, t2030],
                            [t2013, t2014, t2015],
                            0.20000000298023224_f32,
                        );
                    }
                }
            } else {
                t2031 = !(2.0_f32 > t1898);
                if t2031 {
                } else {
                    t2032 = (t1856 * 4.800000190734863_f32);
                    t2033 = (t1857 * 4.800000190734863_f32);
                    t2034 = (t1858 * 4.800000190734863_f32);
                    t2035 = other.get(4);
                    t2036 = (t2032 + t2035);
                    t2037 = other.get(8);
                    t2038 = (t2033 + t2037);
                    t2039 = other.get(12);
                    t2040 = (t2034 + t2039);
                    plane(
                        v,
                        [t2036, t2038, t2040],
                        [t1856, t1857, t1858],
                        0.20000000298023224_f32,
                    );
                }
                t2041 = !(6.5_f32 > t1898);
                if t2041 {
                } else {
                    t2042 = (t1856 * 4.800000190734863_f32);
                    t2043 = (t1857 * 4.800000190734863_f32);
                    t2044 = (t1858 * 4.800000190734863_f32);
                    t2045 = other.get(4);
                    t2046 = (t2045 - t2042);
                    t2047 = other.get(8);
                    t2048 = (t2047 - t2043);
                    t2049 = other.get(12);
                    t2050 = (t2049 - t2044);
                    plane(
                        v,
                        [t2046, t2048, t2050],
                        [t1856, t1857, t1858],
                        0.20000000298023224_f32,
                    );
                }
                t2051 = (t1883 * 2.0_f32);
                t2052 = (t1881 * 2.0_f32);
                t2053 = (t1879 * 2.0_f32);
                t2054 = (t1856 * 4.800000190734863_f32);
                t2055 = (t1857 * 4.800000190734863_f32);
                t2056 = (t1858 * 4.800000190734863_f32);
                t2057 = other.get(4);
                t2058 = (t2054 + t2057);
                t2059 = other.get(8);
                t2060 = (t2055 + t2059);
                t2061 = other.get(12);
                t2062 = (t2056 + t2061);
                t2063 = (t2051 + t2058);
                t2064 = (t2052 + t2060);
                t2065 = (t2053 + t2062);
                line(
                    v,
                    [t2063, t2064, t2065],
                    [t1872, t1873, t1874],
                    0.20000000298023224_f32,
                );
                t2066 = (t1883 * 6.5_f32);
                t2067 = (t1881 * 6.5_f32);
                t2068 = (t1879 * 6.5_f32);
                t2069 = (t1856 * 4.800000190734863_f32);
                t2070 = (t1857 * 4.800000190734863_f32);
                t2071 = (t1858 * 4.800000190734863_f32);
                t2072 = other.get(4);
                t2073 = (t2072 - t2069);
                t2074 = other.get(8);
                t2075 = (t2074 - t2070);
                t2076 = other.get(12);
                t2077 = (t2076 - t2071);
                t2078 = (t2066 + t2073);
                t2079 = (t2067 + t2075);
                t2080 = (t2068 + t2077);
                line(
                    v,
                    [t2078, t2079, t2080],
                    [t1872, t1873, t1874],
                    0.20000000298023224_f32,
                );
                t2081 = !(t1894 > -4.800000190734863_f32);
                if t2081 {
                } else {
                    t2082 = !(4.800000190734863_f32 > t1894);
                    if t2082 {
                    } else {
                        t2083 = (t1856 * 0.4472135901451111_f32);
                        t2084 = (t1857 * 0.4472135901451111_f32);
                        t2085 = (t1858 * 0.4472135901451111_f32);
                        t2086 = (t1883 * 0.8944271802902222_f32);
                        t2087 = (t1881 * 0.8944271802902222_f32);
                        t2088 = (t1879 * 0.8944271802902222_f32);
                        t2089 = (t2083 + t2086);
                        t2090 = (t2084 + t2087);
                        t2091 = (t2085 + t2088);
                        t2092 = (t1856 * 5.0_f32);
                        t2093 = (t1857 * 5.0_f32);
                        t2094 = (t1858 * 5.0_f32);
                        t2095 = (t1883 * 1.0_f32);
                        t2096 = (t1881 * 1.0_f32);
                        t2097 = (t1879 * 1.0_f32);
                        t2098 = other.get(4);
                        t2099 = (t2095 + t2098);
                        t2100 = other.get(8);
                        t2101 = (t2096 + t2100);
                        t2102 = other.get(12);
                        t2103 = (t2097 + t2102);
                        t2104 = (t2092 + t2099);
                        t2105 = (t2093 + t2101);
                        t2106 = (t2094 + t2103);
                        plane(v, [t2104, t2105, t2106], [t2089, t2090, t2091], 0.5_f32);
                    }
                    t2113 = !(t1894 > -4.800000190734863_f32);
                    if t2113 {
                    } else {
                        t2114 = !(4.800000190734863_f32 > t1894);
                        if t2114 {
                        } else {
                            t2115 = (t1894 * 0.46875_f32);
                            t2116 = (t2115 + t1898);
                            t2117 = !(4.25_f32 > t2116);
                            if t2117 {
                            } else {
                                t2118 = (t1872 * 7.800000190734863_f32);
                                t2119 = (t1873 * 7.800000190734863_f32);
                                t2120 = (t1874 * 7.800000190734863_f32);
                                t2121 = other.get(4);
                                t2122 = (t2118 + t2121);
                                t2123 = other.get(8);
                                t2124 = (t2119 + t2123);
                                t2125 = other.get(12);
                                t2126 = (t2120 + t2125);
                                plane(
                                    v,
                                    [t2122, t2124, t2126],
                                    [t1872, t1873, t1874],
                                    0.20000000298023224_f32,
                                );
                                t2127 = (t1872 * 7.800000190734863_f32);
                                t2128 = (t1873 * 7.800000190734863_f32);
                                t2129 = (t1874 * 7.800000190734863_f32);
                                t2130 = other.get(4);
                                t2131 = (t2130 - t2127);
                                t2132 = other.get(8);
                                t2133 = (t2132 - t2128);
                                t2134 = other.get(12);
                                t2135 = (t2134 - t2129);
                                plane(
                                    v,
                                    [t2131, t2133, t2135],
                                    [t1872, t1873, t1874],
                                    0.20000000298023224_f32,
                                );
                            }
                            t2142 = (t1856 * 2.0_f32);
                            t2143 = (t1857 * 2.0_f32);
                            t2144 = (t1858 * 2.0_f32);
                            t2145 = (t2142 - t1883);
                            t2146 = (t2143 - t1881);
                            t2147 = (t2144 - t1879);
                            t2148 = (t1883 * 4.25_f32);
                            t2149 = (t1881 * 4.25_f32);
                            t2150 = (t1879 * 4.25_f32);
                            t2151 = (t1872 * 7.800000190734863_f32);
                            t2152 = (t1873 * 7.800000190734863_f32);
                            t2153 = (t1874 * 7.800000190734863_f32);
                            t2154 = other.get(4);
                            t2155 = (t2151 + t2154);
                            t2156 = other.get(8);
                            t2157 = (t2152 + t2156);
                            t2158 = other.get(12);
                            t2159 = (t2153 + t2158);
                            t2160 = (t2148 + t2155);
                            t2161 = (t2149 + t2157);
                            t2162 = (t2150 + t2159);
                            line(
                                v,
                                [t2160, t2161, t2162],
                                [t2145, t2146, t2147],
                                0.20000000298023224_f32,
                            );
                            t2163 = (t1856 * 2.0_f32);
                            t2164 = (t1857 * 2.0_f32);
                            t2165 = (t1858 * 2.0_f32);
                            t2166 = (t2163 - t1883);
                            t2167 = (t2164 - t1881);
                            t2168 = (t2165 - t1879);
                            t2169 = (t1883 * 4.25_f32);
                            t2170 = (t1881 * 4.25_f32);
                            t2171 = (t1879 * 4.25_f32);
                            t2172 = (t1872 * 7.800000190734863_f32);
                            t2173 = (t1873 * 7.800000190734863_f32);
                            t2174 = (t1874 * 7.800000190734863_f32);
                            t2175 = other.get(4);
                            t2176 = (t2175 - t2172);
                            t2177 = other.get(8);
                            t2178 = (t2177 - t2173);
                            t2179 = other.get(12);
                            t2180 = (t2179 - t2174);
                            t2181 = (t2169 + t2176);
                            t2182 = (t2170 + t2178);
                            t2183 = (t2171 + t2180);
                            line(
                                v,
                                [t2181, t2182, t2183],
                                [t2166, t2167, t2168],
                                0.20000000298023224_f32,
                            );
                        }
                    }
                }
            }
        }
        t2202 = !(2.0_f32 > t1898);
        if t2202 {
        } else {
            t2203 = (t1856 * 4.800000190734863_f32);
            t2204 = (t1857 * 4.800000190734863_f32);
            t2205 = (t1858 * 4.800000190734863_f32);
            t2206 = (t1872 * 7.800000190734863_f32);
            t2207 = (t1873 * 7.800000190734863_f32);
            t2208 = (t1874 * 7.800000190734863_f32);
            t2209 = other.get(4);
            t2210 = (t2206 + t2209);
            t2211 = other.get(8);
            t2212 = (t2207 + t2211);
            t2213 = other.get(12);
            t2214 = (t2208 + t2213);
            t2215 = (t2203 + t2210);
            t2216 = (t2204 + t2212);
            t2217 = (t2205 + t2214);
            line(
                v,
                [t2215, t2216, t2217],
                [t1883, t1881, t1879],
                0.20000000298023224_f32,
            );
            t2218 = (t1856 * 4.800000190734863_f32);
            t2219 = (t1857 * 4.800000190734863_f32);
            t2220 = (t1858 * 4.800000190734863_f32);
            t2221 = (t1872 * 7.800000190734863_f32);
            t2222 = (t1873 * 7.800000190734863_f32);
            t2223 = (t1874 * 7.800000190734863_f32);
            t2224 = other.get(4);
            t2225 = (t2224 - t2221);
            t2226 = other.get(8);
            t2227 = (t2226 - t2222);
            t2228 = other.get(12);
            t2229 = (t2228 - t2223);
            t2230 = (t2218 + t2225);
            t2231 = (t2219 + t2227);
            t2232 = (t2220 + t2229);
            line(
                v,
                [t2230, t2231, t2232],
                [t1883, t1881, t1879],
                0.20000000298023224_f32,
            );
        }
        t2233 = !(6.5_f32 > t1898);
        if t2233 {
        } else {
            t2234 = (t1856 * 4.800000190734863_f32);
            t2235 = (t1857 * 4.800000190734863_f32);
            t2236 = (t1858 * 4.800000190734863_f32);
            t2237 = (t1872 * 7.800000190734863_f32);
            t2238 = (t1873 * 7.800000190734863_f32);
            t2239 = (t1874 * 7.800000190734863_f32);
            t2240 = other.get(4);
            t2241 = (t2237 + t2240);
            t2242 = other.get(8);
            t2243 = (t2238 + t2242);
            t2244 = other.get(12);
            t2245 = (t2239 + t2244);
            t2246 = (t2241 - t2234);
            t2247 = (t2243 - t2235);
            t2248 = (t2245 - t2236);
            line(
                v,
                [t2246, t2247, t2248],
                [t1883, t1881, t1879],
                0.20000000298023224_f32,
            );
            t2249 = (t1856 * 4.800000190734863_f32);
            t2250 = (t1857 * 4.800000190734863_f32);
            t2251 = (t1858 * 4.800000190734863_f32);
            t2252 = (t1872 * 7.800000190734863_f32);
            t2253 = (t1873 * 7.800000190734863_f32);
            t2254 = (t1874 * 7.800000190734863_f32);
            t2255 = other.get(4);
            t2256 = (t2255 - t2252);
            t2257 = other.get(8);
            t2258 = (t2257 - t2253);
            t2259 = other.get(12);
            t2260 = (t2259 - t2254);
            t2261 = (t2256 - t2249);
            t2262 = (t2258 - t2250);
            t2263 = (t2260 - t2251);
            line(
                v,
                [t2261, t2262, t2263],
                [t1883, t1881, t1879],
                0.20000000298023224_f32,
            );
        }
        t2264 = (t1883 * 2.0_f32);
        t2265 = (t1881 * 2.0_f32);
        t2266 = (t1879 * 2.0_f32);
        t2267 = (t1856 * 4.800000190734863_f32);
        t2268 = (t1857 * 4.800000190734863_f32);
        t2269 = (t1858 * 4.800000190734863_f32);
        t2270 = (t1872 * 7.800000190734863_f32);
        t2271 = (t1873 * 7.800000190734863_f32);
        t2272 = (t1874 * 7.800000190734863_f32);
        t2273 = other.get(4);
        t2274 = (t2270 + t2273);
        t2275 = other.get(8);
        t2276 = (t2271 + t2275);
        t2277 = other.get(12);
        t2278 = (t2272 + t2277);
        t2279 = (t2267 + t2274);
        t2280 = (t2268 + t2276);
        t2281 = (t2269 + t2278);
        t2282 = (t2264 + t2279);
        t2283 = (t2265 + t2280);
        t2284 = (t2266 + t2281);
        point(v, [t2282, t2283, t2284], 0.20000000298023224_f32, 1.0_f32);
        t2286 = (t1883 * 2.0_f32);
        t2287 = (t1881 * 2.0_f32);
        t2288 = (t1879 * 2.0_f32);
        t2289 = (t1856 * 4.800000190734863_f32);
        t2290 = (t1857 * 4.800000190734863_f32);
        t2291 = (t1858 * 4.800000190734863_f32);
        t2292 = (t1872 * 7.800000190734863_f32);
        t2293 = (t1873 * 7.800000190734863_f32);
        t2294 = (t1874 * 7.800000190734863_f32);
        t2295 = other.get(4);
        t2296 = (t2295 - t2292);
        t2297 = other.get(8);
        t2298 = (t2297 - t2293);
        t2299 = other.get(12);
        t2300 = (t2299 - t2294);
        t2301 = (t2289 + t2296);
        t2302 = (t2290 + t2298);
        t2303 = (t2291 + t2300);
        t2304 = (t2286 + t2301);
        t2305 = (t2287 + t2302);
        t2306 = (t2288 + t2303);
        point(v, [t2304, t2305, t2306], 0.20000000298023224_f32, 1.0_f32);
        t2308 = (t1883 * 6.5_f32);
        t2309 = (t1881 * 6.5_f32);
        t2310 = (t1879 * 6.5_f32);
        t2311 = (t1856 * 4.800000190734863_f32);
        t2312 = (t1857 * 4.800000190734863_f32);
        t2313 = (t1858 * 4.800000190734863_f32);
        t2314 = (t1872 * 7.800000190734863_f32);
        t2315 = (t1873 * 7.800000190734863_f32);
        t2316 = (t1874 * 7.800000190734863_f32);
        t2317 = other.get(4);
        t2318 = (t2314 + t2317);
        t2319 = other.get(8);
        t2320 = (t2315 + t2319);
        t2321 = other.get(12);
        t2322 = (t2316 + t2321);
        t2323 = (t2318 - t2311);
        t2324 = (t2320 - t2312);
        t2325 = (t2322 - t2313);
        t2326 = (t2308 + t2323);
        t2327 = (t2309 + t2324);
        t2328 = (t2310 + t2325);
        point(v, [t2326, t2327, t2328], 0.20000000298023224_f32, 1.0_f32);
        t2330 = (t1883 * 6.5_f32);
        t2331 = (t1881 * 6.5_f32);
        t2332 = (t1879 * 6.5_f32);
        t2333 = (t1856 * 4.800000190734863_f32);
        t2334 = (t1857 * 4.800000190734863_f32);
        t2335 = (t1858 * 4.800000190734863_f32);
        t2336 = (t1872 * 7.800000190734863_f32);
        t2337 = (t1873 * 7.800000190734863_f32);
        t2338 = (t1874 * 7.800000190734863_f32);
        t2339 = other.get(4);
        t2340 = (t2339 - t2336);
        t2341 = other.get(8);
        t2342 = (t2341 - t2337);
        t2343 = other.get(12);
        t2344 = (t2343 - t2338);
        t2345 = (t2340 - t2333);
        t2346 = (t2342 - t2334);
        t2347 = (t2344 - t2335);
        t2348 = (t2330 + t2345);
        t2349 = (t2331 + t2346);
        t2350 = (t2332 + t2347);
        point(v, [t2348, t2349, t2350], 0.20000000298023224_f32, 1.0_f32);
    }
}
fn kind_15(v: &mut ObjectRecord, other: &mut ObjectRecord, scratch: &mut V3) {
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
    let mut t2377: f32 = 0.0;
    let mut t2378: f32 = 0.0;
    let mut t2379: f32 = 0.0;
    let mut t2380: f32 = 0.0;
    let mut t2381: f32 = 0.0;
    let mut t2382: f32 = 0.0;
    let mut t2383: f32 = 0.0;
    let mut t2384: f32 = 0.0;
    let mut t2385: f32 = 0.0;
    let mut t2386: f32 = 0.0;
    let mut t2387: f32 = 0.0;
    let mut t2388: f32 = 0.0;
    let mut t2389: f32 = 0.0;
    let mut t2390: f32 = 0.0;
    let mut t2391: f32 = 0.0;
    let mut t2392: f32 = 0.0;
    let mut t2393: f32 = 0.0;
    let mut t2394: f32 = 0.0;
    let mut t2395: f32 = 0.0;
    let mut t2396: f32 = 0.0;
    let mut t2397: f32 = 0.0;
    let mut t2398: bool = false;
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
    let mut t2419: f32 = 0.0;
    let mut t2420: f32 = 0.0;
    let mut t2421: f32 = 0.0;
    let mut t2422: f32 = 0.0;
    let mut t2423: f32 = 0.0;
    let mut t2424: f32 = 0.0;
    let mut t2425: f32 = 0.0;
    let mut t2426: f32 = 0.0;
    let mut t2427: f32 = 0.0;
    let mut t2428: f32 = 0.0;
    let mut t2429: f32 = 0.0;
    let mut t2430: f32 = 0.0;
    let mut t2399: bool = false;
    let mut t2400: f32 = 0.0;
    let mut t2401: f32 = 0.0;
    let mut t2402: f32 = 0.0;
    let mut t2403: f32 = 0.0;
    let mut t2404: f32 = 0.0;
    let mut t2405: f32 = 0.0;
    t2355 = (v.vec(4)[0] - other.vec(4)[0]);
    t2356 = (v.vec(4)[1] - other.vec(4)[1]);
    t2357 = (v.vec(4)[2] - other.vec(4)[2]);
    t2358 = v.get(48);
    t2359 = (t2358 + 5.5_f32);
    t2360 = (t2355 * t2355);
    t2361 = (t2357 * t2357);
    t2362 = (t2359 * t2359);
    t2363 = (t2360 + t2361);
    t2364 = !(t2362 > t2363);
    if t2364 {
    } else {
        t2365 = other.get(16);
        t2366 = other.get(20);
        t2367 = other.get(24);
        scratch[0] = t2365;
        scratch[1] = t2366;
        scratch[2] = t2367;
        t2368 = (t2366 * 0.0_f32);
        t2369 = (t2365 * 0.0_f32);
        t2370 = (t2367 * 0.0_f32);
        t2371 = (t2367 - t2368);
        t2372 = (t2368 - t2365);
        t2373 = (t2369 - t2370);
        t2374 = (t2371 * t2371);
        t2375 = (t2373 * t2373);
        t2376 = (t2375 + t2374);
        t2377 = (t2372 * t2372);
        t2378 = (t2376 + t2377);
        t2379 = sqrt(t2378);
        t2380 = (t2379 + 0.0010000000474974513_f32);
        t2381 = (t2371 / t2380);
        t2382 = (t2373 / t2380);
        t2383 = (t2372 / t2380);
        t2384 = (t2381 * t2366);
        t2385 = (t2382 * t2365);
        t2386 = (t2381 * t2367);
        t2387 = (t2385 - t2384);
        t2388 = (t2382 * t2367);
        t2389 = (t2383 * t2366);
        t2390 = (t2383 * t2365);
        t2391 = (t2389 - t2388);
        t2392 = (t2386 - t2390);
        t2393 = (t2356 * t2366);
        t2394 = (t2355 * t2365);
        t2395 = (t2357 * t2367);
        t2396 = (t2394 + t2393);
        t2397 = (t2396 + t2395);
        t2398 = !(t2397 > -3.0_f32);
        if t2398 {
        } else {
            t2399 = !(2.5_f32 > t2397);
            if t2399 {
            } else {
                t2400 = other.get(4);
                t2401 = (t2391 + t2400);
                t2402 = other.get(8);
                t2403 = (t2392 + t2402);
                t2404 = other.get(12);
                t2405 = (t2387 + t2404);
                line(v, [t2401, t2403, t2405], [t2365, t2366, t2367], 2.0_f32);
            }
        }
        t2406 = (t2365 * 2.5_f32);
        t2407 = (t2366 * 2.5_f32);
        t2408 = (t2367 * 2.5_f32);
        t2409 = other.get(4);
        t2410 = (t2406 + t2409);
        t2411 = other.get(8);
        t2412 = (t2407 + t2411);
        t2413 = other.get(12);
        t2414 = (t2408 + t2413);
        t2415 = (t2391 + t2410);
        t2416 = (t2392 + t2412);
        t2417 = (t2387 + t2414);
        point(v, [t2415, t2416, t2417], 2.0_f32, 1.0_f32);
        t2419 = (t2365 * 3.0_f32);
        t2420 = (t2366 * 3.0_f32);
        t2421 = (t2367 * 3.0_f32);
        t2422 = other.get(4);
        t2423 = (t2422 - t2419);
        t2424 = other.get(8);
        t2425 = (t2424 - t2420);
        t2426 = other.get(12);
        t2427 = (t2426 - t2421);
        t2428 = (t2391 + t2423);
        t2429 = (t2392 + t2425);
        t2430 = (t2387 + t2427);
        point(v, [t2428, t2429, t2430], 2.0_f32, 1.0_f32);
    }
}
fn kind_16(v: &mut ObjectRecord, other: &mut ObjectRecord, scratch: &mut V3) {
    let mut t2435: f32 = 0.0;
    let mut t2436: f32 = 0.0;
    let mut t2437: f32 = 0.0;
    let mut t2438: f32 = 0.0;
    let mut t2439: f32 = 0.0;
    let mut t2440: f32 = 0.0;
    let mut t2441: f32 = 0.0;
    let mut t2442: f32 = 0.0;
    let mut t2443: f32 = 0.0;
    let mut t2444: bool = false;
    let mut t2445: f32 = 0.0;
    let mut t2446: f32 = 0.0;
    let mut t2447: f32 = 0.0;
    let mut t2448: f32 = 0.0;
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
    let mut t2483: bool = false;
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
    let mut t2484: bool = false;
    let mut t2504: bool = false;
    let mut t2485: bool = false;
    let mut t2505: bool = false;
    let mut t2525: bool = false;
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
    let mut t2506: bool = false;
    let mut t2526: bool = false;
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
    let mut t2527: f32 = 0.0;
    let mut t2528: f32 = 0.0;
    let mut t2529: f32 = 0.0;
    t2435 = (v.vec(4)[0] - other.vec(4)[0]);
    t2436 = (v.vec(4)[1] - other.vec(4)[1]);
    t2437 = (v.vec(4)[2] - other.vec(4)[2]);
    t2438 = v.get(48);
    t2439 = (t2438 + 4.300000190734863_f32);
    t2440 = (t2435 * t2435);
    t2441 = (t2437 * t2437);
    t2442 = (t2439 * t2439);
    t2443 = (t2440 + t2441);
    t2444 = !(t2442 > t2443);
    if t2444 {
    } else {
        t2445 = other.get(16);
        t2446 = other.get(20);
        t2447 = other.get(24);
        scratch[0] = t2445;
        scratch[1] = t2446;
        scratch[2] = t2447;
        t2448 = (t2446 * 0.0_f32);
        t2449 = (t2445 * 0.0_f32);
        t2450 = (t2447 * 0.0_f32);
        t2451 = (t2447 - t2448);
        t2452 = (t2448 - t2445);
        t2453 = (t2449 - t2450);
        t2454 = (t2451 * t2451);
        t2455 = (t2453 * t2453);
        t2456 = (t2455 + t2454);
        t2457 = (t2452 * t2452);
        t2458 = (t2456 + t2457);
        t2459 = sqrt(t2458);
        t2460 = (t2459 + 0.0010000000474974513_f32);
        t2461 = (t2451 / t2460);
        t2462 = (t2453 / t2460);
        t2463 = (t2452 / t2460);
        t2464 = (t2461 * t2446);
        t2465 = (t2461 * t2447);
        t2466 = (t2463 * t2446);
        t2467 = (t2462 * t2445);
        t2468 = (t2467 - t2464);
        t2469 = (t2463 * t2445);
        t2470 = (t2465 - t2469);
        t2471 = (t2462 * t2447);
        t2472 = (t2466 - t2471);
        t2473 = (t2436 * t2446);
        t2474 = (t2436 * t2462);
        t2475 = (t2435 * t2461);
        t2476 = (t2435 * t2445);
        t2477 = (t2474 + t2475);
        t2478 = (t2437 * t2447);
        t2479 = (t2476 + t2473);
        t2480 = (t2437 * t2463);
        t2481 = (t2477 + t2480);
        t2482 = (t2479 + t2478);
        t2483 = !(t2482 > -3.5999999046325684_f32);
        if t2483 {
            t2484 = !(t2481 > -1.100000023841858_f32);
            if t2484 {
            } else {
                t2485 = !(1.100000023841858_f32 > t2481);
                if t2485 {
                } else {
                    t2486 = (t2445 * 3.5999999046325684_f32);
                    t2487 = (t2446 * 3.5999999046325684_f32);
                    t2488 = (t2447 * 3.5999999046325684_f32);
                    t2489 = other.get(4);
                    t2490 = (t2486 + t2489);
                    t2491 = other.get(8);
                    t2492 = (t2487 + t2491);
                    t2493 = other.get(12);
                    t2494 = (t2488 + t2493);
                    line(
                        v,
                        [t2490, t2492, t2494],
                        [t2461, t2462, t2463],
                        0.4000000059604645_f32,
                    );
                    t2495 = (t2445 * 3.5999999046325684_f32);
                    t2496 = (t2446 * 3.5999999046325684_f32);
                    t2497 = (t2447 * 3.5999999046325684_f32);
                    t2498 = other.get(4);
                    t2499 = (t2498 - t2495);
                    t2500 = other.get(8);
                    t2501 = (t2500 - t2496);
                    t2502 = other.get(12);
                    t2503 = (t2502 - t2497);
                    line(
                        v,
                        [t2499, t2501, t2503],
                        [t2461, t2462, t2463],
                        0.4000000059604645_f32,
                    );
                }
            }
        } else {
            t2504 = !(3.5999999046325684_f32 > t2482);
            if t2504 {
                t2505 = !(t2481 > -1.100000023841858_f32);
                if t2505 {
                } else {
                    t2506 = !(1.100000023841858_f32 > t2481);
                    if t2506 {
                    } else {
                        t2507 = (t2445 * 3.5999999046325684_f32);
                        t2508 = (t2446 * 3.5999999046325684_f32);
                        t2509 = (t2447 * 3.5999999046325684_f32);
                        t2510 = other.get(4);
                        t2511 = (t2507 + t2510);
                        t2512 = other.get(8);
                        t2513 = (t2508 + t2512);
                        t2514 = other.get(12);
                        t2515 = (t2509 + t2514);
                        line(
                            v,
                            [t2511, t2513, t2515],
                            [t2461, t2462, t2463],
                            0.4000000059604645_f32,
                        );
                        t2516 = (t2445 * 3.5999999046325684_f32);
                        t2517 = (t2446 * 3.5999999046325684_f32);
                        t2518 = (t2447 * 3.5999999046325684_f32);
                        t2519 = other.get(4);
                        t2520 = (t2519 - t2516);
                        t2521 = other.get(8);
                        t2522 = (t2521 - t2517);
                        t2523 = other.get(12);
                        t2524 = (t2523 - t2518);
                        line(
                            v,
                            [t2520, t2522, t2524],
                            [t2461, t2462, t2463],
                            0.4000000059604645_f32,
                        );
                    }
                }
            } else {
                t2525 = !(t2481 > -1.100000023841858_f32);
                if t2525 {
                } else {
                    t2526 = !(1.100000023841858_f32 > t2481);
                    if t2526 {
                    } else {
                        t2527 = other.get(4);
                        t2528 = other.get(8);
                        t2529 = other.get(12);
                        plane(
                            v,
                            [t2527, t2528, t2529],
                            [t2472, t2470, t2468],
                            0.4000000059604645_f32,
                        );
                    }
                }
                t2530 = (t2461 * 1.100000023841858_f32);
                t2531 = (t2462 * 1.100000023841858_f32);
                t2532 = (t2463 * 1.100000023841858_f32);
                t2533 = other.get(4);
                t2534 = (t2530 + t2533);
                t2535 = other.get(8);
                t2536 = (t2531 + t2535);
                t2537 = other.get(12);
                t2538 = (t2532 + t2537);
                line(
                    v,
                    [t2534, t2536, t2538],
                    [t2445, t2446, t2447],
                    0.4000000059604645_f32,
                );
                t2539 = (t2461 * 1.100000023841858_f32);
                t2540 = (t2462 * 1.100000023841858_f32);
                t2541 = (t2463 * 1.100000023841858_f32);
                t2542 = other.get(4);
                t2543 = (t2542 - t2539);
                t2544 = other.get(8);
                t2545 = (t2544 - t2540);
                t2546 = other.get(12);
                t2547 = (t2546 - t2541);
                line(
                    v,
                    [t2543, t2545, t2547],
                    [t2445, t2446, t2447],
                    0.4000000059604645_f32,
                );
            }
        }
        t2548 = (t2461 * 1.100000023841858_f32);
        t2549 = (t2462 * 1.100000023841858_f32);
        t2550 = (t2463 * 1.100000023841858_f32);
        t2551 = (t2445 * 3.5999999046325684_f32);
        t2552 = (t2446 * 3.5999999046325684_f32);
        t2553 = (t2447 * 3.5999999046325684_f32);
        t2554 = other.get(4);
        t2555 = (t2551 + t2554);
        t2556 = other.get(8);
        t2557 = (t2552 + t2556);
        t2558 = other.get(12);
        t2559 = (t2553 + t2558);
        t2560 = (t2548 + t2555);
        t2561 = (t2549 + t2557);
        t2562 = (t2550 + t2559);
        point(v, [t2560, t2561, t2562], 0.4000000059604645_f32, 1.0_f32);
        t2564 = (t2461 * 1.100000023841858_f32);
        t2565 = (t2462 * 1.100000023841858_f32);
        t2566 = (t2463 * 1.100000023841858_f32);
        t2567 = (t2445 * 3.5999999046325684_f32);
        t2568 = (t2446 * 3.5999999046325684_f32);
        t2569 = (t2447 * 3.5999999046325684_f32);
        t2570 = other.get(4);
        t2571 = (t2567 + t2570);
        t2572 = other.get(8);
        t2573 = (t2568 + t2572);
        t2574 = other.get(12);
        t2575 = (t2569 + t2574);
        t2576 = (t2571 - t2564);
        t2577 = (t2573 - t2565);
        t2578 = (t2575 - t2566);
        point(v, [t2576, t2577, t2578], 0.4000000059604645_f32, 1.0_f32);
        t2580 = (t2461 * 1.100000023841858_f32);
        t2581 = (t2462 * 1.100000023841858_f32);
        t2582 = (t2463 * 1.100000023841858_f32);
        t2583 = (t2445 * 3.5999999046325684_f32);
        t2584 = (t2446 * 3.5999999046325684_f32);
        t2585 = (t2447 * 3.5999999046325684_f32);
        t2586 = other.get(4);
        t2587 = (t2586 - t2583);
        t2588 = other.get(8);
        t2589 = (t2588 - t2584);
        t2590 = other.get(12);
        t2591 = (t2590 - t2585);
        t2592 = (t2580 + t2587);
        t2593 = (t2581 + t2589);
        t2594 = (t2582 + t2591);
        point(v, [t2592, t2593, t2594], 0.4000000059604645_f32, 1.0_f32);
        t2596 = (t2461 * 1.100000023841858_f32);
        t2597 = (t2462 * 1.100000023841858_f32);
        t2598 = (t2463 * 1.100000023841858_f32);
        t2599 = (t2445 * 3.5999999046325684_f32);
        t2600 = (t2446 * 3.5999999046325684_f32);
        t2601 = (t2447 * 3.5999999046325684_f32);
        t2602 = other.get(4);
        t2603 = (t2602 - t2599);
        t2604 = other.get(8);
        t2605 = (t2604 - t2600);
        t2606 = other.get(12);
        t2607 = (t2606 - t2601);
        t2608 = (t2603 - t2596);
        t2609 = (t2605 - t2597);
        t2610 = (t2607 - t2598);
        point(v, [t2608, t2609, t2610], 0.4000000059604645_f32, 1.0_f32);
    }
}
fn kind_17(v: &mut ObjectRecord, other: &mut ObjectRecord, scratch: &mut V3) {
    let mut t2615: f32 = 0.0;
    let mut t2616: f32 = 0.0;
    let mut t2617: f32 = 0.0;
    let mut t2618: f32 = 0.0;
    let mut t2619: f32 = 0.0;
    let mut t2620: f32 = 0.0;
    let mut t2621: f32 = 0.0;
    let mut t2622: f32 = 0.0;
    let mut t2623: f32 = 0.0;
    let mut t2624: bool = false;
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
    let mut t2668: bool = false;
    let mut t2669: bool = false;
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
    let mut t3934: f32 = 0.0;
    let mut t3935: f32 = 0.0;
    let mut t3936: f32 = 0.0;
    let mut t3937: f32 = 0.0;
    let mut t3938: f32 = 0.0;
    let mut t3939: f32 = 0.0;
    let mut t3940: f32 = 0.0;
    let mut t3942: f32 = 0.0;
    let mut t3943: f32 = 0.0;
    let mut t3944: f32 = 0.0;
    let mut t3945: f32 = 0.0;
    let mut t3946: f32 = 0.0;
    let mut t3947: f32 = 0.0;
    let mut t3948: f32 = 0.0;
    let mut t3949: f32 = 0.0;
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
    let mut t3962: f32 = 0.0;
    let mut t2670: bool = false;
    let mut t3803: f32 = 0.0;
    let mut t3804: f32 = 0.0;
    let mut t3805: f32 = 0.0;
    let mut t3806: f32 = 0.0;
    let mut t3807: f32 = 0.0;
    let mut t3808: f32 = 0.0;
    let mut t3809: f32 = 0.0;
    let mut t3810: f32 = 0.0;
    let mut t3811: f32 = 0.0;
    let mut t3812: bool = false;
    let mut t3835: f32 = 0.0;
    let mut t3836: f32 = 0.0;
    let mut t3837: f32 = 0.0;
    let mut t3838: bool = false;
    let mut t3860: f32 = 0.0;
    let mut t3861: f32 = 0.0;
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
    let mut t3897: f32 = 0.0;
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
    let mut t2671: bool = false;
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
    let mut t3469: bool = false;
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
    let mut t3531: bool = false;
    let mut t3761: f32 = 0.0;
    let mut t3762: f32 = 0.0;
    let mut t3763: f32 = 0.0;
    let mut t3764: f32 = 0.0;
    let mut t3765: f32 = 0.0;
    let mut t3766: f32 = 0.0;
    let mut t3767: f32 = 0.0;
    let mut t3768: f32 = 0.0;
    let mut t3769: f32 = 0.0;
    let mut t3770: f32 = 0.0;
    let mut t3771: f32 = 0.0;
    let mut t3772: f32 = 0.0;
    let mut t3773: f32 = 0.0;
    let mut t3774: f32 = 0.0;
    let mut t3775: f32 = 0.0;
    let mut t3776: f32 = 0.0;
    let mut t3777: f32 = 0.0;
    let mut t3778: f32 = 0.0;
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
    let mut t3791: f32 = 0.0;
    let mut t3792: f32 = 0.0;
    let mut t3793: f32 = 0.0;
    let mut t3794: f32 = 0.0;
    let mut t3795: f32 = 0.0;
    let mut t3796: f32 = 0.0;
    let mut t3797: f32 = 0.0;
    let mut t3798: f32 = 0.0;
    let mut t3799: f32 = 0.0;
    let mut t3800: f32 = 0.0;
    let mut t3801: f32 = 0.0;
    let mut t3802: f32 = 0.0;
    let mut t3813: bool = false;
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
    let mut t3849: f32 = 0.0;
    let mut t3850: f32 = 0.0;
    let mut t3851: f32 = 0.0;
    let mut t3852: f32 = 0.0;
    let mut t3853: f32 = 0.0;
    let mut t3854: f32 = 0.0;
    let mut t3855: f32 = 0.0;
    let mut t3856: f32 = 0.0;
    let mut t2672: bool = false;
    let mut t3193: bool = false;
    let mut t3204: bool = false;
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
    let mut t3470: bool = false;
    let mut t3532: bool = false;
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
    let mut t3725: f32 = 0.0;
    let mut t3726: f32 = 0.0;
    let mut t3727: f32 = 0.0;
    let mut t3728: bool = false;
    let mut t3814: f32 = 0.0;
    let mut t3815: f32 = 0.0;
    let mut t3816: f32 = 0.0;
    let mut t3817: f32 = 0.0;
    let mut t3818: f32 = 0.0;
    let mut t3819: f32 = 0.0;
    let mut t3820: f32 = 0.0;
    let mut t3821: f32 = 0.0;
    let mut t3822: f32 = 0.0;
    let mut t3823: f32 = 0.0;
    let mut t3824: f32 = 0.0;
    let mut t3825: f32 = 0.0;
    let mut t3826: f32 = 0.0;
    let mut t3827: f32 = 0.0;
    let mut t3828: f32 = 0.0;
    let mut t2673: bool = false;
    let mut t2835: f32 = 0.0;
    let mut t2836: f32 = 0.0;
    let mut t2837: f32 = 0.0;
    let mut t2838: f32 = 0.0;
    let mut t2839: f32 = 0.0;
    let mut t2840: f32 = 0.0;
    let mut t2841: f32 = 0.0;
    let mut t2842: f32 = 0.0;
    let mut t2843: f32 = 0.0;
    let mut t2844: f32 = 0.0;
    let mut t2845: f32 = 0.0;
    let mut t2846: f32 = 0.0;
    let mut t2847: f32 = 0.0;
    let mut t2848: f32 = 0.0;
    let mut t2849: f32 = 0.0;
    let mut t2850: f32 = 0.0;
    let mut t2851: f32 = 0.0;
    let mut t2852: f32 = 0.0;
    let mut t2853: f32 = 0.0;
    let mut t2854: f32 = 0.0;
    let mut t2855: f32 = 0.0;
    let mut t2856: f32 = 0.0;
    let mut t2857: f32 = 0.0;
    let mut t2858: bool = false;
    let mut t2897: f32 = 0.0;
    let mut t2898: f32 = 0.0;
    let mut t2899: f32 = 0.0;
    let mut t2900: f32 = 0.0;
    let mut t2901: f32 = 0.0;
    let mut t2902: f32 = 0.0;
    let mut t2903: f32 = 0.0;
    let mut t2904: f32 = 0.0;
    let mut t2905: f32 = 0.0;
    let mut t2906: f32 = 0.0;
    let mut t2907: f32 = 0.0;
    let mut t2908: f32 = 0.0;
    let mut t2909: f32 = 0.0;
    let mut t2910: f32 = 0.0;
    let mut t2911: f32 = 0.0;
    let mut t2912: f32 = 0.0;
    let mut t2913: f32 = 0.0;
    let mut t2914: f32 = 0.0;
    let mut t2915: f32 = 0.0;
    let mut t2916: f32 = 0.0;
    let mut t2917: f32 = 0.0;
    let mut t2918: f32 = 0.0;
    let mut t2919: f32 = 0.0;
    let mut t2920: f32 = 0.0;
    let mut t2921: f32 = 0.0;
    let mut t2922: bool = false;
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
    let mut t3170: f32 = 0.0;
    let mut t3171: f32 = 0.0;
    let mut t3172: f32 = 0.0;
    let mut t3173: f32 = 0.0;
    let mut t3174: f32 = 0.0;
    let mut t3175: f32 = 0.0;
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
    let mut t3194: bool = false;
    let mut t3205: bool = false;
    let mut t3286: bool = false;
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
    let mut t3533: bool = false;
    let mut t3593: f32 = 0.0;
    let mut t3594: bool = false;
    let mut t3729: f32 = 0.0;
    let mut t3730: f32 = 0.0;
    let mut t3731: f32 = 0.0;
    let mut t3732: f32 = 0.0;
    let mut t3733: f32 = 0.0;
    let mut t3734: f32 = 0.0;
    let mut t3735: f32 = 0.0;
    let mut t3736: f32 = 0.0;
    let mut t3737: f32 = 0.0;
    let mut t3738: f32 = 0.0;
    let mut t3739: f32 = 0.0;
    let mut t3740: f32 = 0.0;
    let mut t3741: f32 = 0.0;
    let mut t3742: f32 = 0.0;
    let mut t3743: f32 = 0.0;
    let mut t3744: f32 = 0.0;
    let mut t3745: f32 = 0.0;
    let mut t3746: f32 = 0.0;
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
    let mut t2718: f32 = 0.0;
    let mut t2719: f32 = 0.0;
    let mut t2720: f32 = 0.0;
    let mut t2721: f32 = 0.0;
    let mut t2722: f32 = 0.0;
    let mut t2723: f32 = 0.0;
    let mut t2724: f32 = 0.0;
    let mut t2725: f32 = 0.0;
    let mut t2726: f32 = 0.0;
    let mut t2727: bool = false;
    let mut t2750: f32 = 0.0;
    let mut t2751: f32 = 0.0;
    let mut t2752: f32 = 0.0;
    let mut t2753: bool = false;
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
    let mut t2824: f32 = 0.0;
    let mut t2825: f32 = 0.0;
    let mut t2826: f32 = 0.0;
    let mut t2827: f32 = 0.0;
    let mut t2828: f32 = 0.0;
    let mut t2829: f32 = 0.0;
    let mut t2830: f32 = 0.0;
    let mut t2831: f32 = 0.0;
    let mut t2832: f32 = 0.0;
    let mut t2833: f32 = 0.0;
    let mut t2834: f32 = 0.0;
    let mut t2859: bool = false;
    let mut t2923: bool = false;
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
    let mut t3109: f32 = 0.0;
    let mut t3110: f32 = 0.0;
    let mut t3111: f32 = 0.0;
    let mut t3112: f32 = 0.0;
    let mut t3113: f32 = 0.0;
    let mut t3114: f32 = 0.0;
    let mut t3115: f32 = 0.0;
    let mut t3116: f32 = 0.0;
    let mut t3117: f32 = 0.0;
    let mut t3118: f32 = 0.0;
    let mut t3119: bool = false;
    let mut t3195: f32 = 0.0;
    let mut t3196: f32 = 0.0;
    let mut t3197: f32 = 0.0;
    let mut t3198: f32 = 0.0;
    let mut t3199: f32 = 0.0;
    let mut t3200: f32 = 0.0;
    let mut t3201: f32 = 0.0;
    let mut t3202: f32 = 0.0;
    let mut t3203: f32 = 0.0;
    let mut t3206: bool = false;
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
    let mut t3269: f32 = 0.0;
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
    let mut t3282: f32 = 0.0;
    let mut t3283: f32 = 0.0;
    let mut t3284: f32 = 0.0;
    let mut t3285: f32 = 0.0;
    let mut t3287: bool = false;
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
    let mut t3534: bool = false;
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
    let mut t3595: bool = false;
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
    let mut t2728: bool = false;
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
    let mut t2924: bool = false;
    let mut t2984: f32 = 0.0;
    let mut t2985: bool = false;
    let mut t3120: f32 = 0.0;
    let mut t3121: f32 = 0.0;
    let mut t3122: f32 = 0.0;
    let mut t3123: f32 = 0.0;
    let mut t3124: f32 = 0.0;
    let mut t3125: f32 = 0.0;
    let mut t3126: f32 = 0.0;
    let mut t3127: f32 = 0.0;
    let mut t3128: f32 = 0.0;
    let mut t3129: f32 = 0.0;
    let mut t3130: f32 = 0.0;
    let mut t3131: f32 = 0.0;
    let mut t3132: f32 = 0.0;
    let mut t3133: f32 = 0.0;
    let mut t3134: f32 = 0.0;
    let mut t3135: f32 = 0.0;
    let mut t3136: f32 = 0.0;
    let mut t3137: f32 = 0.0;
    let mut t3207: bool = false;
    let mut t3288: bool = false;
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
    let mut t3535: bool = false;
    let mut t3596: bool = false;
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
    let mut t2925: bool = false;
    let mut t2948: f32 = 0.0;
    let mut t2949: f32 = 0.0;
    let mut t2950: f32 = 0.0;
    let mut t2951: f32 = 0.0;
    let mut t2952: f32 = 0.0;
    let mut t2953: f32 = 0.0;
    let mut t2954: f32 = 0.0;
    let mut t2955: f32 = 0.0;
    let mut t2956: f32 = 0.0;
    let mut t2957: f32 = 0.0;
    let mut t2958: f32 = 0.0;
    let mut t2959: f32 = 0.0;
    let mut t2960: f32 = 0.0;
    let mut t2961: f32 = 0.0;
    let mut t2962: f32 = 0.0;
    let mut t2963: f32 = 0.0;
    let mut t2964: f32 = 0.0;
    let mut t2965: f32 = 0.0;
    let mut t2966: f32 = 0.0;
    let mut t2967: f32 = 0.0;
    let mut t2968: f32 = 0.0;
    let mut t2969: f32 = 0.0;
    let mut t2970: f32 = 0.0;
    let mut t2971: f32 = 0.0;
    let mut t2972: f32 = 0.0;
    let mut t2973: f32 = 0.0;
    let mut t2974: f32 = 0.0;
    let mut t2975: f32 = 0.0;
    let mut t2976: f32 = 0.0;
    let mut t2977: f32 = 0.0;
    let mut t2986: bool = false;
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
    let mut t3289: bool = false;
    let mut t3536: f32 = 0.0;
    let mut t3537: f32 = 0.0;
    let mut t3538: f32 = 0.0;
    let mut t3539: f32 = 0.0;
    let mut t3540: f32 = 0.0;
    let mut t3541: f32 = 0.0;
    let mut t3542: f32 = 0.0;
    let mut t3543: f32 = 0.0;
    let mut t3544: f32 = 0.0;
    let mut t3597: bool = false;
    let mut t2926: bool = false;
    let mut t2987: bool = false;
    let mut t3010: f32 = 0.0;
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
    let mut t3598: f32 = 0.0;
    let mut t3599: f32 = 0.0;
    let mut t3600: f32 = 0.0;
    let mut t3601: f32 = 0.0;
    let mut t3602: f32 = 0.0;
    let mut t3603: f32 = 0.0;
    let mut t3604: f32 = 0.0;
    let mut t3605: f32 = 0.0;
    let mut t3606: f32 = 0.0;
    let mut t2927: f32 = 0.0;
    let mut t2928: f32 = 0.0;
    let mut t2929: f32 = 0.0;
    let mut t2930: f32 = 0.0;
    let mut t2931: f32 = 0.0;
    let mut t2932: f32 = 0.0;
    let mut t2933: f32 = 0.0;
    let mut t2934: f32 = 0.0;
    let mut t2935: f32 = 0.0;
    let mut t2988: bool = false;
    let mut t2989: f32 = 0.0;
    let mut t2990: f32 = 0.0;
    let mut t2991: f32 = 0.0;
    let mut t2992: f32 = 0.0;
    let mut t2993: f32 = 0.0;
    let mut t2994: f32 = 0.0;
    let mut t2995: f32 = 0.0;
    let mut t2996: f32 = 0.0;
    let mut t2997: f32 = 0.0;
    t2615 = (v.vec(4)[0] - other.vec(4)[0]);
    t2616 = (v.vec(4)[1] - other.vec(4)[1]);
    t2617 = (v.vec(4)[2] - other.vec(4)[2]);
    t2618 = v.get(48);
    t2619 = (t2618 + 21.0_f32);
    t2620 = (t2615 * t2615);
    t2621 = (t2617 * t2617);
    t2622 = (t2619 * t2619);
    t2623 = (t2620 + t2621);
    t2624 = !(t2622 > t2623);
    if t2624 {
    } else {
        t2625 = other.get(16);
        t2626 = other.get(20);
        t2627 = other.get(24);
        scratch[0] = t2625;
        scratch[1] = t2626;
        scratch[2] = t2627;
        t2628 = (t2626 * 0.0_f32);
        t2629 = (t2625 * 0.0_f32);
        t2630 = (t2627 * 0.0_f32);
        t2631 = (t2627 - t2628);
        t2632 = (t2628 - t2625);
        t2633 = (t2629 - t2630);
        t2634 = (t2631 * t2631);
        t2635 = (t2633 * t2633);
        t2636 = (t2635 + t2634);
        t2637 = (t2632 * t2632);
        t2638 = (t2636 + t2637);
        t2639 = sqrt(t2638);
        t2640 = (t2639 + 0.0010000000474974513_f32);
        t2641 = (t2631 / t2640);
        t2642 = (t2633 / t2640);
        t2643 = (t2632 / t2640);
        t2644 = (t2641 * t2626);
        t2645 = (t2641 * t2627);
        t2646 = (t2643 * t2626);
        t2647 = (t2642 * t2625);
        t2648 = (t2647 - t2644);
        t2649 = (t2643 * t2625);
        t2650 = (t2645 - t2649);
        t2651 = (t2642 * t2627);
        t2652 = (t2646 - t2651);
        t2653 = (t2616 * t2642);
        t2654 = (t2616 * t2650);
        t2655 = (t2615 * t2641);
        t2656 = (t2653 + t2655);
        t2657 = (t2617 * t2643);
        t2658 = (t2656 + t2657);
        t2659 = (t2615 * t2652);
        t2660 = (t2654 + t2659);
        t2661 = (t2617 * t2648);
        t2662 = (t2660 + t2661);
        t2663 = (t2616 * t2626);
        t2664 = (t2617 * t2627);
        t2665 = (t2615 * t2625);
        t2666 = (t2665 + t2663);
        t2667 = (t2666 + t2664);
        t2668 = !(t2667 > 20.0_f32);
        if t2668 {
            t2669 = !(t2667 > 9.0_f32);
            if t2669 {
                t2670 = !(t2667 > 7.0_f32);
                if t2670 {
                    t2671 = !(t2667 > -7.0_f32);
                    if t2671 {
                        t2672 = !(t2667 > -9.0_f32);
                        if t2672 {
                            t2673 = !(t2667 > -20.0_f32);
                            if t2673 {
                                t2674 = (t2652 * 0.44999998807907104_f32);
                                t2675 = (t2650 * 0.44999998807907104_f32);
                                t2676 = (t2648 * 0.44999998807907104_f32);
                                t2677 = (t2625 * 20.0_f32);
                                t2678 = (t2626 * 20.0_f32);
                                t2679 = (t2627 * 20.0_f32);
                                t2680 = (t2641 * 6.0_f32);
                                t2681 = (t2642 * 6.0_f32);
                                t2682 = (t2643 * 6.0_f32);
                                t2683 = other.get(4);
                                t2684 = (t2683 - t2680);
                                t2685 = other.get(8);
                                t2686 = (t2685 - t2681);
                                t2687 = other.get(12);
                                t2688 = (t2687 - t2682);
                                t2689 = (t2684 - t2677);
                                t2690 = (t2686 - t2678);
                                t2691 = (t2688 - t2679);
                                t2692 = (t2689 - t2674);
                                t2693 = (t2690 - t2675);
                                t2694 = (t2691 - t2676);
                                point(v, [t2692, t2693, t2694], 0.4000000059604645_f32, 1.0_f32);
                                t2696 = (t2652 * 0.44999998807907104_f32);
                                t2697 = (t2650 * 0.44999998807907104_f32);
                                t2698 = (t2648 * 0.44999998807907104_f32);
                                t2699 = (t2625 * 20.0_f32);
                                t2700 = (t2626 * 20.0_f32);
                                t2701 = (t2627 * 20.0_f32);
                                t2702 = (t2641 * 6.0_f32);
                                t2703 = (t2642 * 6.0_f32);
                                t2704 = (t2643 * 6.0_f32);
                                t2705 = other.get(4);
                                t2706 = (t2702 + t2705);
                                t2707 = other.get(8);
                                t2708 = (t2703 + t2707);
                                t2709 = other.get(12);
                                t2710 = (t2704 + t2709);
                                t2711 = (t2706 - t2699);
                                t2712 = (t2708 - t2700);
                                t2713 = (t2710 - t2701);
                                t2714 = (t2711 - t2696);
                                t2715 = (t2712 - t2697);
                                t2716 = (t2713 - t2698);
                                point(v, [t2714, t2715, t2716], 0.4000000059604645_f32, 1.0_f32);
                            } else {
                                t2718 = (t2625 * 0.2982749938964844_f32);
                                t2719 = (t2626 * 0.2982749938964844_f32);
                                t2720 = (t2627 * 0.2982749938964844_f32);
                                t2721 = (t2652 * 0.954479992389679_f32);
                                t2722 = (t2650 * 0.954479992389679_f32);
                                t2723 = (t2648 * 0.954479992389679_f32);
                                t2724 = (t2721 - t2718);
                                t2725 = (t2722 - t2719);
                                t2726 = (t2723 - t2720);
                                t2727 = !(t2658 > -6.0_f32);
                                if t2727 {
                                } else {
                                    t2728 = !(6.0_f32 > t2658);
                                    if t2728 {
                                    } else {
                                        t2729 = (t2724 * 0.25_f32);
                                        t2730 = (t2725 * 0.25_f32);
                                        t2731 = (t2726 * 0.25_f32);
                                        t2732 = (t2625 * 16.0_f32);
                                        t2733 = (t2626 * 16.0_f32);
                                        t2734 = (t2627 * 16.0_f32);
                                        t2735 = other.get(4);
                                        t2736 = (t2735 - t2732);
                                        t2737 = other.get(8);
                                        t2738 = (t2737 - t2733);
                                        t2739 = other.get(12);
                                        t2740 = (t2739 - t2734);
                                        t2741 = (t2736 - t2729);
                                        t2742 = (t2738 - t2730);
                                        t2743 = (t2740 - t2731);
                                        plane(
                                            v,
                                            [t2741, t2742, t2743],
                                            [t2724, t2725, t2726],
                                            0.25_f32,
                                        );
                                    }
                                }
                                t2750 = (t2667 + 16.0_f32);
                                t2751 = (t2750 * 0.3125_f32);
                                t2752 = (t2662 - t2751);
                                t2753 = !(0.800000011920929_f32 > t2752);
                                if t2753 {
                                } else {
                                    t2754 = (t2641 * 6.0_f32);
                                    t2755 = (t2642 * 6.0_f32);
                                    t2756 = (t2643 * 6.0_f32);
                                    t2757 = other.get(4);
                                    t2758 = (t2754 + t2757);
                                    t2759 = other.get(8);
                                    t2760 = (t2755 + t2759);
                                    t2761 = other.get(12);
                                    t2762 = (t2756 + t2761);
                                    plane(
                                        v,
                                        [t2758, t2760, t2762],
                                        [t2641, t2642, t2643],
                                        0.4000000059604645_f32,
                                    );
                                    t2763 = (t2641 * 6.0_f32);
                                    t2764 = (t2642 * 6.0_f32);
                                    t2765 = (t2643 * 6.0_f32);
                                    t2766 = other.get(4);
                                    t2767 = (t2766 - t2763);
                                    t2768 = other.get(8);
                                    t2769 = (t2768 - t2764);
                                    t2770 = other.get(12);
                                    t2771 = (t2770 - t2765);
                                    plane(
                                        v,
                                        [t2767, t2769, t2771],
                                        [t2641, t2642, t2643],
                                        0.4000000059604645_f32,
                                    );
                                }
                                t2775 = (t2625 * 8.0_f32);
                                t2776 = (t2626 * 8.0_f32);
                                t2777 = (t2627 * 8.0_f32);
                                t2778 = (t2652 * 3.0_f32);
                                t2779 = (t2650 * 3.0_f32);
                                t2780 = (t2648 * 3.0_f32);
                                t2781 = (t2775 + t2778);
                                t2782 = (t2776 + t2779);
                                t2783 = (t2777 + t2780);
                                t2784 = (t2652 * 0.800000011920929_f32);
                                t2785 = (t2650 * 0.800000011920929_f32);
                                t2786 = (t2648 * 0.800000011920929_f32);
                                t2787 = (t2625 * 16.0_f32);
                                t2788 = (t2626 * 16.0_f32);
                                t2789 = (t2627 * 16.0_f32);
                                t2790 = (t2641 * 6.0_f32);
                                t2791 = (t2642 * 6.0_f32);
                                t2792 = (t2643 * 6.0_f32);
                                t2793 = other.get(4);
                                t2794 = (t2793 - t2790);
                                t2795 = other.get(8);
                                t2796 = (t2795 - t2791);
                                t2797 = other.get(12);
                                t2798 = (t2797 - t2792);
                                t2799 = (t2794 - t2787);
                                t2800 = (t2796 - t2788);
                                t2801 = (t2798 - t2789);
                                t2802 = (t2784 + t2799);
                                t2803 = (t2785 + t2800);
                                t2804 = (t2786 + t2801);
                                line(
                                    v,
                                    [t2802, t2803, t2804],
                                    [t2781, t2782, t2783],
                                    0.4000000059604645_f32,
                                );
                                t2805 = (t2625 * 8.0_f32);
                                t2806 = (t2626 * 8.0_f32);
                                t2807 = (t2627 * 8.0_f32);
                                t2808 = (t2652 * 3.0_f32);
                                t2809 = (t2650 * 3.0_f32);
                                t2810 = (t2648 * 3.0_f32);
                                t2811 = (t2805 + t2808);
                                t2812 = (t2806 + t2809);
                                t2813 = (t2807 + t2810);
                                t2814 = (t2652 * 0.800000011920929_f32);
                                t2815 = (t2650 * 0.800000011920929_f32);
                                t2816 = (t2648 * 0.800000011920929_f32);
                                t2817 = (t2625 * 16.0_f32);
                                t2818 = (t2626 * 16.0_f32);
                                t2819 = (t2627 * 16.0_f32);
                                t2820 = (t2641 * 6.0_f32);
                                t2821 = (t2642 * 6.0_f32);
                                t2822 = (t2643 * 6.0_f32);
                                t2823 = other.get(4);
                                t2824 = (t2820 + t2823);
                                t2825 = other.get(8);
                                t2826 = (t2821 + t2825);
                                t2827 = other.get(12);
                                t2828 = (t2822 + t2827);
                                t2829 = (t2824 - t2817);
                                t2830 = (t2826 - t2818);
                                t2831 = (t2828 - t2819);
                                t2832 = (t2814 + t2829);
                                t2833 = (t2815 + t2830);
                                t2834 = (t2816 + t2831);
                                line(
                                    v,
                                    [t2832, t2833, t2834],
                                    [t2811, t2812, t2813],
                                    0.4000000059604645_f32,
                                );
                            }
                        } else {
                            t2835 = (t2667 + 9.0_f32);
                            t2836 = (-7.0_f32 - t2667);
                            t2837 = (t2652 * t2835);
                            t2838 = (t2650 * t2835);
                            t2839 = (t2648 * t2835);
                            t2840 = (t2625 * 0.2982749938964844_f32);
                            t2841 = (t2626 * 0.2982749938964844_f32);
                            t2842 = (t2627 * 0.2982749938964844_f32);
                            t2843 = (t2652 * 0.954479992389679_f32);
                            t2844 = (t2650 * 0.954479992389679_f32);
                            t2845 = (t2648 * 0.954479992389679_f32);
                            t2846 = (t2843 - t2840);
                            t2847 = (t2844 - t2841);
                            t2848 = (t2845 - t2842);
                            t2849 = (t2846 * t2836);
                            t2850 = (t2847 * t2836);
                            t2851 = (t2848 * t2836);
                            t2852 = (t2837 + t2849);
                            t2853 = (t2838 + t2850);
                            t2854 = (t2839 + t2851);
                            t2855 = (t2852 * 0.5_f32);
                            t2856 = (t2853 * 0.5_f32);
                            t2857 = (t2854 * 0.5_f32);
                            t2858 = !(t2658 > -6.0_f32);
                            if t2858 {
                            } else {
                                t2859 = !(6.0_f32 > t2658);
                                if t2859 {
                                } else {
                                    t2860 = (t2667 + 7.0_f32);
                                    t2861 = (t2855 * 0.25_f32);
                                    t2862 = (t2856 * 0.25_f32);
                                    t2863 = (t2857 * 0.25_f32);
                                    t2864 = (t2860 * t2860);
                                    t2865 = (t2864 * 0.078125_f32);
                                    t2866 = (2.5_f32 - t2865);
                                    t2867 = (t2652 * t2866);
                                    t2868 = (t2650 * t2866);
                                    t2869 = (t2648 * t2866);
                                    t2870 = (t2625 * t2667);
                                    t2871 = (t2626 * t2667);
                                    t2872 = (t2627 * t2667);
                                    t2873 = other.get(4);
                                    t2874 = (t2870 + t2873);
                                    t2875 = other.get(8);
                                    t2876 = (t2871 + t2875);
                                    t2877 = other.get(12);
                                    t2878 = (t2872 + t2877);
                                    t2879 = (t2867 + t2874);
                                    t2880 = (t2868 + t2876);
                                    t2881 = (t2869 + t2878);
                                    t2882 = (t2879 - t2861);
                                    t2883 = (t2880 - t2862);
                                    t2884 = (t2881 - t2863);
                                    plane(
                                        v,
                                        [t2882, t2883, t2884],
                                        [t2855, t2856, t2857],
                                        0.25_f32,
                                    );
                                }
                            }
                            t2897 = (t2625 * t2835);
                            t2898 = (t2626 * t2835);
                            t2899 = (t2627 * t2835);
                            t2900 = (t2652 * 0.2982749938964844_f32);
                            t2901 = (t2650 * 0.2982749938964844_f32);
                            t2902 = (t2648 * 0.2982749938964844_f32);
                            t2903 = (t2625 * 0.954479992389679_f32);
                            t2904 = (t2626 * 0.954479992389679_f32);
                            t2905 = (t2627 * 0.954479992389679_f32);
                            t2906 = (t2900 + t2903);
                            t2907 = (t2901 + t2904);
                            t2908 = (t2902 + t2905);
                            t2909 = (t2906 * t2836);
                            t2910 = (t2907 * t2836);
                            t2911 = (t2908 * t2836);
                            t2912 = (t2897 + t2909);
                            t2913 = (t2898 + t2910);
                            t2914 = (t2899 + t2911);
                            t2915 = (t2912 * 0.5_f32);
                            t2916 = (t2913 * 0.5_f32);
                            t2917 = (t2914 * 0.5_f32);
                            t2918 = (t2667 + 7.0_f32);
                            t2919 = (t2918 * t2918);
                            t2920 = (t2919 * 0.078125_f32);
                            t2921 = (3.299999952316284_f32 - t2920);
                            t2922 = !(-8.0_f32 > t2667);
                            if t2922 {
                                t2923 = !(t2921 > t2662);
                                if t2923 {
                                    t2924 = !(2.0_f32 > t2662);
                                    if t2924 {
                                    } else {
                                        t2925 = !(t2658 > -6.0_f32);
                                        if t2925 {
                                        } else {
                                            t2926 = !(6.0_f32 > t2658);
                                            if t2926 {
                                            } else {
                                                t2927 = (t2625 * 8.0_f32);
                                                t2928 = (t2626 * 8.0_f32);
                                                t2929 = (t2627 * 8.0_f32);
                                                t2930 = other.get(4);
                                                t2931 = (t2930 - t2927);
                                                t2932 = other.get(8);
                                                t2933 = (t2932 - t2928);
                                                t2934 = other.get(12);
                                                t2935 = (t2934 - t2929);
                                                plane(
                                                    v,
                                                    [t2931, t2933, t2935],
                                                    [t2625, t2626, t2627],
                                                    0.4000000059604645_f32,
                                                );
                                            }
                                        }
                                        t2948 = (t2625 * 8.0_f32);
                                        t2949 = (t2626 * 8.0_f32);
                                        t2950 = (t2627 * 8.0_f32);
                                        t2951 = (t2641 * 6.0_f32);
                                        t2952 = (t2642 * 6.0_f32);
                                        t2953 = (t2643 * 6.0_f32);
                                        t2954 = other.get(4);
                                        t2955 = (t2954 - t2951);
                                        t2956 = other.get(8);
                                        t2957 = (t2956 - t2952);
                                        t2958 = other.get(12);
                                        t2959 = (t2958 - t2953);
                                        t2960 = (t2955 - t2948);
                                        t2961 = (t2957 - t2949);
                                        t2962 = (t2959 - t2950);
                                        line(
                                            v,
                                            [t2960, t2961, t2962],
                                            [t2652, t2650, t2648],
                                            0.4000000059604645_f32,
                                        );
                                        t2963 = (t2625 * 8.0_f32);
                                        t2964 = (t2626 * 8.0_f32);
                                        t2965 = (t2627 * 8.0_f32);
                                        t2966 = (t2641 * 6.0_f32);
                                        t2967 = (t2642 * 6.0_f32);
                                        t2968 = (t2643 * 6.0_f32);
                                        t2969 = other.get(4);
                                        t2970 = (t2966 + t2969);
                                        t2971 = other.get(8);
                                        t2972 = (t2967 + t2971);
                                        t2973 = other.get(12);
                                        t2974 = (t2968 + t2973);
                                        t2975 = (t2970 - t2963);
                                        t2976 = (t2972 - t2964);
                                        t2977 = (t2974 - t2965);
                                        line(
                                            v,
                                            [t2975, t2976, t2977],
                                            [t2652, t2650, t2648],
                                            0.4000000059604645_f32,
                                        );
                                    }
                                } else {
                                    t2984 = (2.4000000953674316_f32 - t2920);
                                    t2985 = !(t2662 > t2984);
                                    if t2985 {
                                        t2986 = !(2.0_f32 > t2662);
                                        if t2986 {
                                        } else {
                                            t2987 = !(t2658 > -6.0_f32);
                                            if t2987 {
                                            } else {
                                                t2988 = !(6.0_f32 > t2658);
                                                if t2988 {
                                                } else {
                                                    t2989 = (t2625 * 8.0_f32);
                                                    t2990 = (t2626 * 8.0_f32);
                                                    t2991 = (t2627 * 8.0_f32);
                                                    t2992 = other.get(4);
                                                    t2993 = (t2992 - t2989);
                                                    t2994 = other.get(8);
                                                    t2995 = (t2994 - t2990);
                                                    t2996 = other.get(12);
                                                    t2997 = (t2996 - t2991);
                                                    plane(
                                                        v,
                                                        [t2993, t2995, t2997],
                                                        [t2625, t2626, t2627],
                                                        0.4000000059604645_f32,
                                                    );
                                                }
                                            }
                                            t3010 = (t2625 * 8.0_f32);
                                            t3011 = (t2626 * 8.0_f32);
                                            t3012 = (t2627 * 8.0_f32);
                                            t3013 = (t2641 * 6.0_f32);
                                            t3014 = (t2642 * 6.0_f32);
                                            t3015 = (t2643 * 6.0_f32);
                                            t3016 = other.get(4);
                                            t3017 = (t3016 - t3013);
                                            t3018 = other.get(8);
                                            t3019 = (t3018 - t3014);
                                            t3020 = other.get(12);
                                            t3021 = (t3020 - t3015);
                                            t3022 = (t3017 - t3010);
                                            t3023 = (t3019 - t3011);
                                            t3024 = (t3021 - t3012);
                                            line(
                                                v,
                                                [t3022, t3023, t3024],
                                                [t2652, t2650, t2648],
                                                0.4000000059604645_f32,
                                            );
                                            t3025 = (t2625 * 8.0_f32);
                                            t3026 = (t2626 * 8.0_f32);
                                            t3027 = (t2627 * 8.0_f32);
                                            t3028 = (t2641 * 6.0_f32);
                                            t3029 = (t2642 * 6.0_f32);
                                            t3030 = (t2643 * 6.0_f32);
                                            t3031 = other.get(4);
                                            t3032 = (t3028 + t3031);
                                            t3033 = other.get(8);
                                            t3034 = (t3029 + t3033);
                                            t3035 = other.get(12);
                                            t3036 = (t3030 + t3035);
                                            t3037 = (t3032 - t3025);
                                            t3038 = (t3034 - t3026);
                                            t3039 = (t3036 - t3027);
                                            line(
                                                v,
                                                [t3037, t3038, t3039],
                                                [t2652, t2650, t2648],
                                                0.4000000059604645_f32,
                                            );
                                        }
                                    } else {
                                        t3046 = (t2641 * 6.0_f32);
                                        t3047 = (t2642 * 6.0_f32);
                                        t3048 = (t2643 * 6.0_f32);
                                        t3049 = other.get(4);
                                        t3050 = (t3046 + t3049);
                                        t3051 = other.get(8);
                                        t3052 = (t3047 + t3051);
                                        t3053 = other.get(12);
                                        t3054 = (t3048 + t3053);
                                        plane(
                                            v,
                                            [t3050, t3052, t3054],
                                            [t2641, t2642, t2643],
                                            0.4000000059604645_f32,
                                        );
                                        t3055 = (t2641 * 6.0_f32);
                                        t3056 = (t2642 * 6.0_f32);
                                        t3057 = (t2643 * 6.0_f32);
                                        t3058 = other.get(4);
                                        t3059 = (t3058 - t3055);
                                        t3060 = other.get(8);
                                        t3061 = (t3060 - t3056);
                                        t3062 = other.get(12);
                                        t3063 = (t3062 - t3057);
                                        plane(
                                            v,
                                            [t3059, t3061, t3063],
                                            [t2641, t2642, t2643],
                                            0.4000000059604645_f32,
                                        );
                                    }
                                }
                                t3076 = (2.4000000953674316_f32 - t2920);
                                t3077 = (t2652 * t3076);
                                t3078 = (t2650 * t3076);
                                t3079 = (t2648 * t3076);
                                t3080 = (t2625 * t2667);
                                t3081 = (t2626 * t2667);
                                t3082 = (t2627 * t2667);
                                t3083 = (t2641 * 6.0_f32);
                                t3084 = (t2642 * 6.0_f32);
                                t3085 = (t2643 * 6.0_f32);
                                t3086 = other.get(4);
                                t3087 = (t3086 - t3083);
                                t3088 = other.get(8);
                                t3089 = (t3088 - t3084);
                                t3090 = other.get(12);
                                t3091 = (t3090 - t3085);
                                t3092 = (t3080 + t3087);
                                t3093 = (t3081 + t3089);
                                t3094 = (t3082 + t3091);
                                t3095 = (t3077 + t3092);
                                t3096 = (t3078 + t3093);
                                t3097 = (t3079 + t3094);
                                line(
                                    v,
                                    [t3095, t3096, t3097],
                                    [t2915, t2916, t2917],
                                    0.4000000059604645_f32,
                                );
                                t3098 = (t2652 * t3076);
                                t3099 = (t2650 * t3076);
                                t3100 = (t2648 * t3076);
                                t3101 = (t2625 * t2667);
                                t3102 = (t2626 * t2667);
                                t3103 = (t2627 * t2667);
                                t3104 = (t2641 * 6.0_f32);
                                t3105 = (t2642 * 6.0_f32);
                                t3106 = (t2643 * 6.0_f32);
                                t3107 = other.get(4);
                                t3108 = (t3104 + t3107);
                                t3109 = other.get(8);
                                t3110 = (t3105 + t3109);
                                t3111 = other.get(12);
                                t3112 = (t3106 + t3111);
                                t3113 = (t3101 + t3108);
                                t3114 = (t3102 + t3110);
                                t3115 = (t3103 + t3112);
                                t3116 = (t3098 + t3113);
                                t3117 = (t3099 + t3114);
                                t3118 = (t3100 + t3115);
                                line(
                                    v,
                                    [t3116, t3117, t3118],
                                    [t2915, t2916, t2917],
                                    0.4000000059604645_f32,
                                );
                            } else {
                                t3119 = !(t2921 > t2662);
                                if t3119 {
                                } else {
                                    t3120 = (t2641 * 6.0_f32);
                                    t3121 = (t2642 * 6.0_f32);
                                    t3122 = (t2643 * 6.0_f32);
                                    t3123 = other.get(4);
                                    t3124 = (t3120 + t3123);
                                    t3125 = other.get(8);
                                    t3126 = (t3121 + t3125);
                                    t3127 = other.get(12);
                                    t3128 = (t3122 + t3127);
                                    plane(
                                        v,
                                        [t3124, t3126, t3128],
                                        [t2641, t2642, t2643],
                                        0.4000000059604645_f32,
                                    );
                                    t3129 = (t2641 * 6.0_f32);
                                    t3130 = (t2642 * 6.0_f32);
                                    t3131 = (t2643 * 6.0_f32);
                                    t3132 = other.get(4);
                                    t3133 = (t3132 - t3129);
                                    t3134 = other.get(8);
                                    t3135 = (t3134 - t3130);
                                    t3136 = other.get(12);
                                    t3137 = (t3136 - t3131);
                                    plane(
                                        v,
                                        [t3133, t3135, t3137],
                                        [t2641, t2642, t2643],
                                        0.4000000059604645_f32,
                                    );
                                }
                            }
                            t3151 = (t2652 * t2921);
                            t3152 = (t2650 * t2921);
                            t3153 = (t2648 * t2921);
                            t3154 = (t2625 * t2667);
                            t3155 = (t2626 * t2667);
                            t3156 = (t2627 * t2667);
                            t3157 = (t2641 * 6.0_f32);
                            t3158 = (t2642 * 6.0_f32);
                            t3159 = (t2643 * 6.0_f32);
                            t3160 = other.get(4);
                            t3161 = (t3160 - t3157);
                            t3162 = other.get(8);
                            t3163 = (t3162 - t3158);
                            t3164 = other.get(12);
                            t3165 = (t3164 - t3159);
                            t3166 = (t3154 + t3161);
                            t3167 = (t3155 + t3163);
                            t3168 = (t3156 + t3165);
                            t3169 = (t3151 + t3166);
                            t3170 = (t3152 + t3167);
                            t3171 = (t3153 + t3168);
                            line(
                                v,
                                [t3169, t3170, t3171],
                                [t2915, t2916, t2917],
                                0.4000000059604645_f32,
                            );
                            t3172 = (t2652 * t2921);
                            t3173 = (t2650 * t2921);
                            t3174 = (t2648 * t2921);
                            t3175 = (t2625 * t2667);
                            t3176 = (t2626 * t2667);
                            t3177 = (t2627 * t2667);
                            t3178 = (t2641 * 6.0_f32);
                            t3179 = (t2642 * 6.0_f32);
                            t3180 = (t2643 * 6.0_f32);
                            t3181 = other.get(4);
                            t3182 = (t3178 + t3181);
                            t3183 = other.get(8);
                            t3184 = (t3179 + t3183);
                            t3185 = other.get(12);
                            t3186 = (t3180 + t3185);
                            t3187 = (t3175 + t3182);
                            t3188 = (t3176 + t3184);
                            t3189 = (t3177 + t3186);
                            t3190 = (t3172 + t3187);
                            t3191 = (t3173 + t3188);
                            t3192 = (t3174 + t3189);
                            line(
                                v,
                                [t3190, t3191, t3192],
                                [t2915, t2916, t2917],
                                0.4000000059604645_f32,
                            );
                        }
                    } else {
                        t3193 = !(t2658 > -6.0_f32);
                        if t3193 {
                        } else {
                            t3194 = !(6.0_f32 > t2658);
                            if t3194 {
                            } else {
                                t3195 = (t2652 * 2.25_f32);
                                t3196 = (t2650 * 2.25_f32);
                                t3197 = (t2648 * 2.25_f32);
                                t3198 = other.get(4);
                                t3199 = (t3195 + t3198);
                                t3200 = other.get(8);
                                t3201 = (t3196 + t3200);
                                t3202 = other.get(12);
                                t3203 = (t3197 + t3202);
                                plane(v, [t3199, t3201, t3203], [t2652, t2650, t2648], 0.25_f32);
                            }
                        }
                        t3204 = !(3.299999952316284_f32 > t2662);
                        if t3204 {
                            t3205 = !(2.0_f32 > t2662);
                            if t3205 {
                            } else {
                                t3206 = !(t2658 > -6.0_f32);
                                if t3206 {
                                } else {
                                    t3207 = !(6.0_f32 > t2658);
                                    if t3207 {
                                    } else {
                                        t3208 = (t2625 * 8.0_f32);
                                        t3209 = (t2626 * 8.0_f32);
                                        t3210 = (t2627 * 8.0_f32);
                                        t3211 = other.get(4);
                                        t3212 = (t3208 + t3211);
                                        t3213 = other.get(8);
                                        t3214 = (t3209 + t3213);
                                        t3215 = other.get(12);
                                        t3216 = (t3210 + t3215);
                                        plane(
                                            v,
                                            [t3212, t3214, t3216],
                                            [t2625, t2626, t2627],
                                            0.4000000059604645_f32,
                                        );
                                        t3217 = (t2625 * 8.0_f32);
                                        t3218 = (t2626 * 8.0_f32);
                                        t3219 = (t2627 * 8.0_f32);
                                        t3220 = other.get(4);
                                        t3221 = (t3220 - t3217);
                                        t3222 = other.get(8);
                                        t3223 = (t3222 - t3218);
                                        t3224 = other.get(12);
                                        t3225 = (t3224 - t3219);
                                        plane(
                                            v,
                                            [t3221, t3223, t3225],
                                            [t2625, t2626, t2627],
                                            0.4000000059604645_f32,
                                        );
                                    }
                                }
                                t3226 = (t2625 * 8.0_f32);
                                t3227 = (t2626 * 8.0_f32);
                                t3228 = (t2627 * 8.0_f32);
                                t3229 = (t2641 * 6.0_f32);
                                t3230 = (t2642 * 6.0_f32);
                                t3231 = (t2643 * 6.0_f32);
                                t3232 = other.get(4);
                                t3233 = (t3232 - t3229);
                                t3234 = other.get(8);
                                t3235 = (t3234 - t3230);
                                t3236 = other.get(12);
                                t3237 = (t3236 - t3231);
                                t3238 = (t3226 + t3233);
                                t3239 = (t3227 + t3235);
                                t3240 = (t3228 + t3237);
                                line(
                                    v,
                                    [t3238, t3239, t3240],
                                    [t2652, t2650, t2648],
                                    0.4000000059604645_f32,
                                );
                                t3241 = (t2625 * 8.0_f32);
                                t3242 = (t2626 * 8.0_f32);
                                t3243 = (t2627 * 8.0_f32);
                                t3244 = (t2641 * 6.0_f32);
                                t3245 = (t2642 * 6.0_f32);
                                t3246 = (t2643 * 6.0_f32);
                                t3247 = other.get(4);
                                t3248 = (t3244 + t3247);
                                t3249 = other.get(8);
                                t3250 = (t3245 + t3249);
                                t3251 = other.get(12);
                                t3252 = (t3246 + t3251);
                                t3253 = (t3241 + t3248);
                                t3254 = (t3242 + t3250);
                                t3255 = (t3243 + t3252);
                                line(
                                    v,
                                    [t3253, t3254, t3255],
                                    [t2652, t2650, t2648],
                                    0.4000000059604645_f32,
                                );
                                t3256 = (t2625 * 8.0_f32);
                                t3257 = (t2626 * 8.0_f32);
                                t3258 = (t2627 * 8.0_f32);
                                t3259 = (t2641 * 6.0_f32);
                                t3260 = (t2642 * 6.0_f32);
                                t3261 = (t2643 * 6.0_f32);
                                t3262 = other.get(4);
                                t3263 = (t3262 - t3259);
                                t3264 = other.get(8);
                                t3265 = (t3264 - t3260);
                                t3266 = other.get(12);
                                t3267 = (t3266 - t3261);
                                t3268 = (t3263 - t3256);
                                t3269 = (t3265 - t3257);
                                t3270 = (t3267 - t3258);
                                line(
                                    v,
                                    [t3268, t3269, t3270],
                                    [t2652, t2650, t2648],
                                    0.4000000059604645_f32,
                                );
                                t3271 = (t2625 * 8.0_f32);
                                t3272 = (t2626 * 8.0_f32);
                                t3273 = (t2627 * 8.0_f32);
                                t3274 = (t2641 * 6.0_f32);
                                t3275 = (t2642 * 6.0_f32);
                                t3276 = (t2643 * 6.0_f32);
                                t3277 = other.get(4);
                                t3278 = (t3274 + t3277);
                                t3279 = other.get(8);
                                t3280 = (t3275 + t3279);
                                t3281 = other.get(12);
                                t3282 = (t3276 + t3281);
                                t3283 = (t3278 - t3271);
                                t3284 = (t3280 - t3272);
                                t3285 = (t3282 - t3273);
                                line(
                                    v,
                                    [t3283, t3284, t3285],
                                    [t2652, t2650, t2648],
                                    0.4000000059604645_f32,
                                );
                            }
                        } else {
                            t3286 = !(t2662 > 2.4000000953674316_f32);
                            if t3286 {
                                t3287 = !(2.0_f32 > t2662);
                                if t3287 {
                                } else {
                                    t3288 = !(t2658 > -6.0_f32);
                                    if t3288 {
                                    } else {
                                        t3289 = !(6.0_f32 > t2658);
                                        if t3289 {
                                        } else {
                                            t3290 = (t2625 * 8.0_f32);
                                            t3291 = (t2626 * 8.0_f32);
                                            t3292 = (t2627 * 8.0_f32);
                                            t3293 = other.get(4);
                                            t3294 = (t3290 + t3293);
                                            t3295 = other.get(8);
                                            t3296 = (t3291 + t3295);
                                            t3297 = other.get(12);
                                            t3298 = (t3292 + t3297);
                                            plane(
                                                v,
                                                [t3294, t3296, t3298],
                                                [t2625, t2626, t2627],
                                                0.4000000059604645_f32,
                                            );
                                            t3299 = (t2625 * 8.0_f32);
                                            t3300 = (t2626 * 8.0_f32);
                                            t3301 = (t2627 * 8.0_f32);
                                            t3302 = other.get(4);
                                            t3303 = (t3302 - t3299);
                                            t3304 = other.get(8);
                                            t3305 = (t3304 - t3300);
                                            t3306 = other.get(12);
                                            t3307 = (t3306 - t3301);
                                            plane(
                                                v,
                                                [t3303, t3305, t3307],
                                                [t2625, t2626, t2627],
                                                0.4000000059604645_f32,
                                            );
                                        }
                                    }
                                    t3308 = (t2625 * 8.0_f32);
                                    t3309 = (t2626 * 8.0_f32);
                                    t3310 = (t2627 * 8.0_f32);
                                    t3311 = (t2641 * 6.0_f32);
                                    t3312 = (t2642 * 6.0_f32);
                                    t3313 = (t2643 * 6.0_f32);
                                    t3314 = other.get(4);
                                    t3315 = (t3314 - t3311);
                                    t3316 = other.get(8);
                                    t3317 = (t3316 - t3312);
                                    t3318 = other.get(12);
                                    t3319 = (t3318 - t3313);
                                    t3320 = (t3308 + t3315);
                                    t3321 = (t3309 + t3317);
                                    t3322 = (t3310 + t3319);
                                    line(
                                        v,
                                        [t3320, t3321, t3322],
                                        [t2652, t2650, t2648],
                                        0.4000000059604645_f32,
                                    );
                                    t3323 = (t2625 * 8.0_f32);
                                    t3324 = (t2626 * 8.0_f32);
                                    t3325 = (t2627 * 8.0_f32);
                                    t3326 = (t2641 * 6.0_f32);
                                    t3327 = (t2642 * 6.0_f32);
                                    t3328 = (t2643 * 6.0_f32);
                                    t3329 = other.get(4);
                                    t3330 = (t3326 + t3329);
                                    t3331 = other.get(8);
                                    t3332 = (t3327 + t3331);
                                    t3333 = other.get(12);
                                    t3334 = (t3328 + t3333);
                                    t3335 = (t3323 + t3330);
                                    t3336 = (t3324 + t3332);
                                    t3337 = (t3325 + t3334);
                                    line(
                                        v,
                                        [t3335, t3336, t3337],
                                        [t2652, t2650, t2648],
                                        0.4000000059604645_f32,
                                    );
                                    t3338 = (t2625 * 8.0_f32);
                                    t3339 = (t2626 * 8.0_f32);
                                    t3340 = (t2627 * 8.0_f32);
                                    t3341 = (t2641 * 6.0_f32);
                                    t3342 = (t2642 * 6.0_f32);
                                    t3343 = (t2643 * 6.0_f32);
                                    t3344 = other.get(4);
                                    t3345 = (t3344 - t3341);
                                    t3346 = other.get(8);
                                    t3347 = (t3346 - t3342);
                                    t3348 = other.get(12);
                                    t3349 = (t3348 - t3343);
                                    t3350 = (t3345 - t3338);
                                    t3351 = (t3347 - t3339);
                                    t3352 = (t3349 - t3340);
                                    line(
                                        v,
                                        [t3350, t3351, t3352],
                                        [t2652, t2650, t2648],
                                        0.4000000059604645_f32,
                                    );
                                    t3353 = (t2625 * 8.0_f32);
                                    t3354 = (t2626 * 8.0_f32);
                                    t3355 = (t2627 * 8.0_f32);
                                    t3356 = (t2641 * 6.0_f32);
                                    t3357 = (t2642 * 6.0_f32);
                                    t3358 = (t2643 * 6.0_f32);
                                    t3359 = other.get(4);
                                    t3360 = (t3356 + t3359);
                                    t3361 = other.get(8);
                                    t3362 = (t3357 + t3361);
                                    t3363 = other.get(12);
                                    t3364 = (t3358 + t3363);
                                    t3365 = (t3360 - t3353);
                                    t3366 = (t3362 - t3354);
                                    t3367 = (t3364 - t3355);
                                    line(
                                        v,
                                        [t3365, t3366, t3367],
                                        [t2652, t2650, t2648],
                                        0.4000000059604645_f32,
                                    );
                                }
                            } else {
                                t3368 = (t2641 * 6.0_f32);
                                t3369 = (t2642 * 6.0_f32);
                                t3370 = (t2643 * 6.0_f32);
                                t3371 = other.get(4);
                                t3372 = (t3368 + t3371);
                                t3373 = other.get(8);
                                t3374 = (t3369 + t3373);
                                t3375 = other.get(12);
                                t3376 = (t3370 + t3375);
                                plane(
                                    v,
                                    [t3372, t3374, t3376],
                                    [t2641, t2642, t2643],
                                    0.4000000059604645_f32,
                                );
                                t3377 = (t2641 * 6.0_f32);
                                t3378 = (t2642 * 6.0_f32);
                                t3379 = (t2643 * 6.0_f32);
                                t3380 = other.get(4);
                                t3381 = (t3380 - t3377);
                                t3382 = other.get(8);
                                t3383 = (t3382 - t3378);
                                t3384 = other.get(12);
                                t3385 = (t3384 - t3379);
                                plane(
                                    v,
                                    [t3381, t3383, t3385],
                                    [t2641, t2642, t2643],
                                    0.4000000059604645_f32,
                                );
                            }
                        }
                        t3386 = (t2652 * 3.299999952316284_f32);
                        t3387 = (t2650 * 3.299999952316284_f32);
                        t3388 = (t2648 * 3.299999952316284_f32);
                        t3389 = (t2641 * 6.0_f32);
                        t3390 = (t2642 * 6.0_f32);
                        t3391 = (t2643 * 6.0_f32);
                        t3392 = other.get(4);
                        t3393 = (t3392 - t3389);
                        t3394 = other.get(8);
                        t3395 = (t3394 - t3390);
                        t3396 = other.get(12);
                        t3397 = (t3396 - t3391);
                        t3398 = (t3386 + t3393);
                        t3399 = (t3387 + t3395);
                        t3400 = (t3388 + t3397);
                        line(
                            v,
                            [t3398, t3399, t3400],
                            [t2625, t2626, t2627],
                            0.4000000059604645_f32,
                        );
                        t3401 = (t2652 * 3.299999952316284_f32);
                        t3402 = (t2650 * 3.299999952316284_f32);
                        t3403 = (t2648 * 3.299999952316284_f32);
                        t3404 = (t2641 * 6.0_f32);
                        t3405 = (t2642 * 6.0_f32);
                        t3406 = (t2643 * 6.0_f32);
                        t3407 = other.get(4);
                        t3408 = (t3404 + t3407);
                        t3409 = other.get(8);
                        t3410 = (t3405 + t3409);
                        t3411 = other.get(12);
                        t3412 = (t3406 + t3411);
                        t3413 = (t3401 + t3408);
                        t3414 = (t3402 + t3410);
                        t3415 = (t3403 + t3412);
                        line(
                            v,
                            [t3413, t3414, t3415],
                            [t2625, t2626, t2627],
                            0.4000000059604645_f32,
                        );
                        t3416 = (t2652 * 2.4000000953674316_f32);
                        t3417 = (t2650 * 2.4000000953674316_f32);
                        t3418 = (t2648 * 2.4000000953674316_f32);
                        t3419 = (t2641 * 6.0_f32);
                        t3420 = (t2642 * 6.0_f32);
                        t3421 = (t2643 * 6.0_f32);
                        t3422 = other.get(4);
                        t3423 = (t3422 - t3419);
                        t3424 = other.get(8);
                        t3425 = (t3424 - t3420);
                        t3426 = other.get(12);
                        t3427 = (t3426 - t3421);
                        t3428 = (t3416 + t3423);
                        t3429 = (t3417 + t3425);
                        t3430 = (t3418 + t3427);
                        line(
                            v,
                            [t3428, t3429, t3430],
                            [t2625, t2626, t2627],
                            0.4000000059604645_f32,
                        );
                        t3431 = (t2652 * 2.4000000953674316_f32);
                        t3432 = (t2650 * 2.4000000953674316_f32);
                        t3433 = (t2648 * 2.4000000953674316_f32);
                        t3434 = (t2641 * 6.0_f32);
                        t3435 = (t2642 * 6.0_f32);
                        t3436 = (t2643 * 6.0_f32);
                        t3437 = other.get(4);
                        t3438 = (t3434 + t3437);
                        t3439 = other.get(8);
                        t3440 = (t3435 + t3439);
                        t3441 = other.get(12);
                        t3442 = (t3436 + t3441);
                        t3443 = (t3431 + t3438);
                        t3444 = (t3432 + t3440);
                        t3445 = (t3433 + t3442);
                        line(
                            v,
                            [t3443, t3444, t3445],
                            [t2625, t2626, t2627],
                            0.4000000059604645_f32,
                        );
                    }
                } else {
                    t3446 = (9.0_f32 - t2667);
                    t3447 = (t2667 - 7.0_f32);
                    t3448 = (t2652 * t3446);
                    t3449 = (t2650 * t3446);
                    t3450 = (t2648 * t3446);
                    t3451 = (t2625 * 0.2982749938964844_f32);
                    t3452 = (t2626 * 0.2982749938964844_f32);
                    t3453 = (t2627 * 0.2982749938964844_f32);
                    t3454 = (t2652 * 0.954479992389679_f32);
                    t3455 = (t2650 * 0.954479992389679_f32);
                    t3456 = (t2648 * 0.954479992389679_f32);
                    t3457 = (t3451 + t3454);
                    t3458 = (t3452 + t3455);
                    t3459 = (t3453 + t3456);
                    t3460 = (t3457 * t3447);
                    t3461 = (t3458 * t3447);
                    t3462 = (t3459 * t3447);
                    t3463 = (t3448 + t3460);
                    t3464 = (t3449 + t3461);
                    t3465 = (t3450 + t3462);
                    t3466 = (t3463 * 0.5_f32);
                    t3467 = (t3464 * 0.5_f32);
                    t3468 = (t3465 * 0.5_f32);
                    t3469 = !(t2658 > -6.0_f32);
                    if t3469 {
                    } else {
                        t3470 = !(6.0_f32 > t2658);
                        if t3470 {
                        } else {
                            t3471 = (t3466 * 0.25_f32);
                            t3472 = (t3467 * 0.25_f32);
                            t3473 = (t3468 * 0.25_f32);
                            t3474 = (t3447 * t3447);
                            t3475 = (t3474 * 0.078125_f32);
                            t3476 = (2.5_f32 - t3475);
                            t3477 = (t2652 * t3476);
                            t3478 = (t2650 * t3476);
                            t3479 = (t2648 * t3476);
                            t3480 = (t2625 * t2667);
                            t3481 = (t2626 * t2667);
                            t3482 = (t2627 * t2667);
                            t3483 = other.get(4);
                            t3484 = (t3480 + t3483);
                            t3485 = other.get(8);
                            t3486 = (t3481 + t3485);
                            t3487 = other.get(12);
                            t3488 = (t3482 + t3487);
                            t3489 = (t3477 + t3484);
                            t3490 = (t3478 + t3486);
                            t3491 = (t3479 + t3488);
                            t3492 = (t3489 - t3471);
                            t3493 = (t3490 - t3472);
                            t3494 = (t3491 - t3473);
                            plane(v, [t3492, t3493, t3494], [t3466, t3467, t3468], 0.25_f32);
                        }
                    }
                    t3507 = (t2625 * t3446);
                    t3508 = (t2626 * t3446);
                    t3509 = (t2627 * t3446);
                    t3510 = (t2652 * 0.2982749938964844_f32);
                    t3511 = (t2650 * 0.2982749938964844_f32);
                    t3512 = (t2648 * 0.2982749938964844_f32);
                    t3513 = (t2625 * 0.954479992389679_f32);
                    t3514 = (t2626 * 0.954479992389679_f32);
                    t3515 = (t2627 * 0.954479992389679_f32);
                    t3516 = (t3513 - t3510);
                    t3517 = (t3514 - t3511);
                    t3518 = (t3515 - t3512);
                    t3519 = (t3516 * t3447);
                    t3520 = (t3517 * t3447);
                    t3521 = (t3518 * t3447);
                    t3522 = (t3507 + t3519);
                    t3523 = (t3508 + t3520);
                    t3524 = (t3509 + t3521);
                    t3525 = (t3522 * 0.5_f32);
                    t3526 = (t3523 * 0.5_f32);
                    t3527 = (t3524 * 0.5_f32);
                    t3528 = (t3447 * t3447);
                    t3529 = (t3528 * 0.078125_f32);
                    t3530 = (3.299999952316284_f32 - t3529);
                    t3531 = !(t2667 > 8.0_f32);
                    if t3531 {
                        t3532 = !(t3530 > t2662);
                        if t3532 {
                            t3533 = !(2.0_f32 > t2662);
                            if t3533 {
                            } else {
                                t3534 = !(t2658 > -6.0_f32);
                                if t3534 {
                                } else {
                                    t3535 = !(6.0_f32 > t2658);
                                    if t3535 {
                                    } else {
                                        t3536 = (t2625 * 8.0_f32);
                                        t3537 = (t2626 * 8.0_f32);
                                        t3538 = (t2627 * 8.0_f32);
                                        t3539 = other.get(4);
                                        t3540 = (t3536 + t3539);
                                        t3541 = other.get(8);
                                        t3542 = (t3537 + t3541);
                                        t3543 = other.get(12);
                                        t3544 = (t3538 + t3543);
                                        plane(
                                            v,
                                            [t3540, t3542, t3544],
                                            [t2625, t2626, t2627],
                                            0.4000000059604645_f32,
                                        );
                                    }
                                }
                                t3557 = (t2625 * 8.0_f32);
                                t3558 = (t2626 * 8.0_f32);
                                t3559 = (t2627 * 8.0_f32);
                                t3560 = (t2641 * 6.0_f32);
                                t3561 = (t2642 * 6.0_f32);
                                t3562 = (t2643 * 6.0_f32);
                                t3563 = other.get(4);
                                t3564 = (t3563 - t3560);
                                t3565 = other.get(8);
                                t3566 = (t3565 - t3561);
                                t3567 = other.get(12);
                                t3568 = (t3567 - t3562);
                                t3569 = (t3557 + t3564);
                                t3570 = (t3558 + t3566);
                                t3571 = (t3559 + t3568);
                                line(
                                    v,
                                    [t3569, t3570, t3571],
                                    [t2652, t2650, t2648],
                                    0.4000000059604645_f32,
                                );
                                t3572 = (t2625 * 8.0_f32);
                                t3573 = (t2626 * 8.0_f32);
                                t3574 = (t2627 * 8.0_f32);
                                t3575 = (t2641 * 6.0_f32);
                                t3576 = (t2642 * 6.0_f32);
                                t3577 = (t2643 * 6.0_f32);
                                t3578 = other.get(4);
                                t3579 = (t3575 + t3578);
                                t3580 = other.get(8);
                                t3581 = (t3576 + t3580);
                                t3582 = other.get(12);
                                t3583 = (t3577 + t3582);
                                t3584 = (t3572 + t3579);
                                t3585 = (t3573 + t3581);
                                t3586 = (t3574 + t3583);
                                line(
                                    v,
                                    [t3584, t3585, t3586],
                                    [t2652, t2650, t2648],
                                    0.4000000059604645_f32,
                                );
                            }
                        } else {
                            t3593 = (2.4000000953674316_f32 - t3529);
                            t3594 = !(t2662 > t3593);
                            if t3594 {
                                t3595 = !(2.0_f32 > t2662);
                                if t3595 {
                                } else {
                                    t3596 = !(t2658 > -6.0_f32);
                                    if t3596 {
                                    } else {
                                        t3597 = !(6.0_f32 > t2658);
                                        if t3597 {
                                        } else {
                                            t3598 = (t2625 * 8.0_f32);
                                            t3599 = (t2626 * 8.0_f32);
                                            t3600 = (t2627 * 8.0_f32);
                                            t3601 = other.get(4);
                                            t3602 = (t3598 + t3601);
                                            t3603 = other.get(8);
                                            t3604 = (t3599 + t3603);
                                            t3605 = other.get(12);
                                            t3606 = (t3600 + t3605);
                                            plane(
                                                v,
                                                [t3602, t3604, t3606],
                                                [t2625, t2626, t2627],
                                                0.4000000059604645_f32,
                                            );
                                        }
                                    }
                                    t3619 = (t2625 * 8.0_f32);
                                    t3620 = (t2626 * 8.0_f32);
                                    t3621 = (t2627 * 8.0_f32);
                                    t3622 = (t2641 * 6.0_f32);
                                    t3623 = (t2642 * 6.0_f32);
                                    t3624 = (t2643 * 6.0_f32);
                                    t3625 = other.get(4);
                                    t3626 = (t3625 - t3622);
                                    t3627 = other.get(8);
                                    t3628 = (t3627 - t3623);
                                    t3629 = other.get(12);
                                    t3630 = (t3629 - t3624);
                                    t3631 = (t3619 + t3626);
                                    t3632 = (t3620 + t3628);
                                    t3633 = (t3621 + t3630);
                                    line(
                                        v,
                                        [t3631, t3632, t3633],
                                        [t2652, t2650, t2648],
                                        0.4000000059604645_f32,
                                    );
                                    t3634 = (t2625 * 8.0_f32);
                                    t3635 = (t2626 * 8.0_f32);
                                    t3636 = (t2627 * 8.0_f32);
                                    t3637 = (t2641 * 6.0_f32);
                                    t3638 = (t2642 * 6.0_f32);
                                    t3639 = (t2643 * 6.0_f32);
                                    t3640 = other.get(4);
                                    t3641 = (t3637 + t3640);
                                    t3642 = other.get(8);
                                    t3643 = (t3638 + t3642);
                                    t3644 = other.get(12);
                                    t3645 = (t3639 + t3644);
                                    t3646 = (t3634 + t3641);
                                    t3647 = (t3635 + t3643);
                                    t3648 = (t3636 + t3645);
                                    line(
                                        v,
                                        [t3646, t3647, t3648],
                                        [t2652, t2650, t2648],
                                        0.4000000059604645_f32,
                                    );
                                }
                            } else {
                                t3655 = (t2641 * 6.0_f32);
                                t3656 = (t2642 * 6.0_f32);
                                t3657 = (t2643 * 6.0_f32);
                                t3658 = other.get(4);
                                t3659 = (t3655 + t3658);
                                t3660 = other.get(8);
                                t3661 = (t3656 + t3660);
                                t3662 = other.get(12);
                                t3663 = (t3657 + t3662);
                                plane(
                                    v,
                                    [t3659, t3661, t3663],
                                    [t2641, t2642, t2643],
                                    0.4000000059604645_f32,
                                );
                                t3664 = (t2641 * 6.0_f32);
                                t3665 = (t2642 * 6.0_f32);
                                t3666 = (t2643 * 6.0_f32);
                                t3667 = other.get(4);
                                t3668 = (t3667 - t3664);
                                t3669 = other.get(8);
                                t3670 = (t3669 - t3665);
                                t3671 = other.get(12);
                                t3672 = (t3671 - t3666);
                                plane(
                                    v,
                                    [t3668, t3670, t3672],
                                    [t2641, t2642, t2643],
                                    0.4000000059604645_f32,
                                );
                            }
                        }
                        t3685 = (2.4000000953674316_f32 - t3529);
                        t3686 = (t2652 * t3685);
                        t3687 = (t2650 * t3685);
                        t3688 = (t2648 * t3685);
                        t3689 = (t2625 * t2667);
                        t3690 = (t2626 * t2667);
                        t3691 = (t2627 * t2667);
                        t3692 = (t2641 * 6.0_f32);
                        t3693 = (t2642 * 6.0_f32);
                        t3694 = (t2643 * 6.0_f32);
                        t3695 = other.get(4);
                        t3696 = (t3695 - t3692);
                        t3697 = other.get(8);
                        t3698 = (t3697 - t3693);
                        t3699 = other.get(12);
                        t3700 = (t3699 - t3694);
                        t3701 = (t3689 + t3696);
                        t3702 = (t3690 + t3698);
                        t3703 = (t3691 + t3700);
                        t3704 = (t3686 + t3701);
                        t3705 = (t3687 + t3702);
                        t3706 = (t3688 + t3703);
                        line(
                            v,
                            [t3704, t3705, t3706],
                            [t3525, t3526, t3527],
                            0.4000000059604645_f32,
                        );
                        t3707 = (t2652 * t3685);
                        t3708 = (t2650 * t3685);
                        t3709 = (t2648 * t3685);
                        t3710 = (t2625 * t2667);
                        t3711 = (t2626 * t2667);
                        t3712 = (t2627 * t2667);
                        t3713 = (t2641 * 6.0_f32);
                        t3714 = (t2642 * 6.0_f32);
                        t3715 = (t2643 * 6.0_f32);
                        t3716 = other.get(4);
                        t3717 = (t3713 + t3716);
                        t3718 = other.get(8);
                        t3719 = (t3714 + t3718);
                        t3720 = other.get(12);
                        t3721 = (t3715 + t3720);
                        t3722 = (t3710 + t3717);
                        t3723 = (t3711 + t3719);
                        t3724 = (t3712 + t3721);
                        t3725 = (t3707 + t3722);
                        t3726 = (t3708 + t3723);
                        t3727 = (t3709 + t3724);
                        line(
                            v,
                            [t3725, t3726, t3727],
                            [t3525, t3526, t3527],
                            0.4000000059604645_f32,
                        );
                    } else {
                        t3728 = !(t3530 > t2662);
                        if t3728 {
                        } else {
                            t3729 = (t2641 * 6.0_f32);
                            t3730 = (t2642 * 6.0_f32);
                            t3731 = (t2643 * 6.0_f32);
                            t3732 = other.get(4);
                            t3733 = (t3729 + t3732);
                            t3734 = other.get(8);
                            t3735 = (t3730 + t3734);
                            t3736 = other.get(12);
                            t3737 = (t3731 + t3736);
                            plane(
                                v,
                                [t3733, t3735, t3737],
                                [t2641, t2642, t2643],
                                0.4000000059604645_f32,
                            );
                            t3738 = (t2641 * 6.0_f32);
                            t3739 = (t2642 * 6.0_f32);
                            t3740 = (t2643 * 6.0_f32);
                            t3741 = other.get(4);
                            t3742 = (t3741 - t3738);
                            t3743 = other.get(8);
                            t3744 = (t3743 - t3739);
                            t3745 = other.get(12);
                            t3746 = (t3745 - t3740);
                            plane(
                                v,
                                [t3742, t3744, t3746],
                                [t2641, t2642, t2643],
                                0.4000000059604645_f32,
                            );
                        }
                    }
                    t3761 = (t2652 * t3530);
                    t3762 = (t2650 * t3530);
                    t3763 = (t2648 * t3530);
                    t3764 = (t2625 * t2667);
                    t3765 = (t2626 * t2667);
                    t3766 = (t2627 * t2667);
                    t3767 = (t2641 * 6.0_f32);
                    t3768 = (t2642 * 6.0_f32);
                    t3769 = (t2643 * 6.0_f32);
                    t3770 = other.get(4);
                    t3771 = (t3770 - t3767);
                    t3772 = other.get(8);
                    t3773 = (t3772 - t3768);
                    t3774 = other.get(12);
                    t3775 = (t3774 - t3769);
                    t3776 = (t3764 + t3771);
                    t3777 = (t3765 + t3773);
                    t3778 = (t3766 + t3775);
                    t3779 = (t3761 + t3776);
                    t3780 = (t3762 + t3777);
                    t3781 = (t3763 + t3778);
                    line(
                        v,
                        [t3779, t3780, t3781],
                        [t3525, t3526, t3527],
                        0.4000000059604645_f32,
                    );
                    t3782 = (t2652 * t3530);
                    t3783 = (t2650 * t3530);
                    t3784 = (t2648 * t3530);
                    t3785 = (t2625 * t2667);
                    t3786 = (t2626 * t2667);
                    t3787 = (t2627 * t2667);
                    t3788 = (t2641 * 6.0_f32);
                    t3789 = (t2642 * 6.0_f32);
                    t3790 = (t2643 * 6.0_f32);
                    t3791 = other.get(4);
                    t3792 = (t3788 + t3791);
                    t3793 = other.get(8);
                    t3794 = (t3789 + t3793);
                    t3795 = other.get(12);
                    t3796 = (t3790 + t3795);
                    t3797 = (t3785 + t3792);
                    t3798 = (t3786 + t3794);
                    t3799 = (t3787 + t3796);
                    t3800 = (t3782 + t3797);
                    t3801 = (t3783 + t3798);
                    t3802 = (t3784 + t3799);
                    line(
                        v,
                        [t3800, t3801, t3802],
                        [t3525, t3526, t3527],
                        0.4000000059604645_f32,
                    );
                }
            } else {
                t3803 = (t2625 * 0.2982749938964844_f32);
                t3804 = (t2626 * 0.2982749938964844_f32);
                t3805 = (t2627 * 0.2982749938964844_f32);
                t3806 = (t2652 * 0.954479992389679_f32);
                t3807 = (t2650 * 0.954479992389679_f32);
                t3808 = (t2648 * 0.954479992389679_f32);
                t3809 = (t3803 + t3806);
                t3810 = (t3804 + t3807);
                t3811 = (t3805 + t3808);
                t3812 = !(t2658 > -6.0_f32);
                if t3812 {
                } else {
                    t3813 = !(6.0_f32 > t2658);
                    if t3813 {
                    } else {
                        t3814 = (t3809 * 0.25_f32);
                        t3815 = (t3810 * 0.25_f32);
                        t3816 = (t3811 * 0.25_f32);
                        t3817 = (t2625 * 16.0_f32);
                        t3818 = (t2626 * 16.0_f32);
                        t3819 = (t2627 * 16.0_f32);
                        t3820 = other.get(4);
                        t3821 = (t3817 + t3820);
                        t3822 = other.get(8);
                        t3823 = (t3818 + t3822);
                        t3824 = other.get(12);
                        t3825 = (t3819 + t3824);
                        t3826 = (t3821 - t3814);
                        t3827 = (t3823 - t3815);
                        t3828 = (t3825 - t3816);
                        plane(v, [t3826, t3827, t3828], [t3809, t3810, t3811], 0.25_f32);
                    }
                }
                t3835 = (t2667 - 16.0_f32);
                t3836 = (t3835 * 0.3125_f32);
                t3837 = (t3836 + t2662);
                t3838 = !(0.800000011920929_f32 > t3837);
                if t3838 {
                } else {
                    t3839 = (t2641 * 6.0_f32);
                    t3840 = (t2642 * 6.0_f32);
                    t3841 = (t2643 * 6.0_f32);
                    t3842 = other.get(4);
                    t3843 = (t3839 + t3842);
                    t3844 = other.get(8);
                    t3845 = (t3840 + t3844);
                    t3846 = other.get(12);
                    t3847 = (t3841 + t3846);
                    plane(
                        v,
                        [t3843, t3845, t3847],
                        [t2641, t2642, t2643],
                        0.4000000059604645_f32,
                    );
                    t3848 = (t2641 * 6.0_f32);
                    t3849 = (t2642 * 6.0_f32);
                    t3850 = (t2643 * 6.0_f32);
                    t3851 = other.get(4);
                    t3852 = (t3851 - t3848);
                    t3853 = other.get(8);
                    t3854 = (t3853 - t3849);
                    t3855 = other.get(12);
                    t3856 = (t3855 - t3850);
                    plane(
                        v,
                        [t3852, t3854, t3856],
                        [t2641, t2642, t2643],
                        0.4000000059604645_f32,
                    );
                }
                t3860 = (t2625 * 8.0_f32);
                t3861 = (t2626 * 8.0_f32);
                t3862 = (t2627 * 8.0_f32);
                t3863 = (t2652 * 3.0_f32);
                t3864 = (t2650 * 3.0_f32);
                t3865 = (t2648 * 3.0_f32);
                t3866 = (t3863 - t3860);
                t3867 = (t3864 - t3861);
                t3868 = (t3865 - t3862);
                t3869 = (t2652 * 0.800000011920929_f32);
                t3870 = (t2650 * 0.800000011920929_f32);
                t3871 = (t2648 * 0.800000011920929_f32);
                t3872 = (t2625 * 16.0_f32);
                t3873 = (t2626 * 16.0_f32);
                t3874 = (t2627 * 16.0_f32);
                t3875 = (t2641 * 6.0_f32);
                t3876 = (t2642 * 6.0_f32);
                t3877 = (t2643 * 6.0_f32);
                t3878 = other.get(4);
                t3879 = (t3878 - t3875);
                t3880 = other.get(8);
                t3881 = (t3880 - t3876);
                t3882 = other.get(12);
                t3883 = (t3882 - t3877);
                t3884 = (t3872 + t3879);
                t3885 = (t3873 + t3881);
                t3886 = (t3874 + t3883);
                t3887 = (t3869 + t3884);
                t3888 = (t3870 + t3885);
                t3889 = (t3871 + t3886);
                line(
                    v,
                    [t3887, t3888, t3889],
                    [t3866, t3867, t3868],
                    0.4000000059604645_f32,
                );
                t3890 = (t2625 * 8.0_f32);
                t3891 = (t2626 * 8.0_f32);
                t3892 = (t2627 * 8.0_f32);
                t3893 = (t2652 * 3.0_f32);
                t3894 = (t2650 * 3.0_f32);
                t3895 = (t2648 * 3.0_f32);
                t3896 = (t3893 - t3890);
                t3897 = (t3894 - t3891);
                t3898 = (t3895 - t3892);
                t3899 = (t2652 * 0.800000011920929_f32);
                t3900 = (t2650 * 0.800000011920929_f32);
                t3901 = (t2648 * 0.800000011920929_f32);
                t3902 = (t2625 * 16.0_f32);
                t3903 = (t2626 * 16.0_f32);
                t3904 = (t2627 * 16.0_f32);
                t3905 = (t2641 * 6.0_f32);
                t3906 = (t2642 * 6.0_f32);
                t3907 = (t2643 * 6.0_f32);
                t3908 = other.get(4);
                t3909 = (t3905 + t3908);
                t3910 = other.get(8);
                t3911 = (t3906 + t3910);
                t3912 = other.get(12);
                t3913 = (t3907 + t3912);
                t3914 = (t3902 + t3909);
                t3915 = (t3903 + t3911);
                t3916 = (t3904 + t3913);
                t3917 = (t3899 + t3914);
                t3918 = (t3900 + t3915);
                t3919 = (t3901 + t3916);
                line(
                    v,
                    [t3917, t3918, t3919],
                    [t3896, t3897, t3898],
                    0.4000000059604645_f32,
                );
            }
        } else {
            t3920 = (t2652 * 0.44999998807907104_f32);
            t3921 = (t2650 * 0.44999998807907104_f32);
            t3922 = (t2648 * 0.44999998807907104_f32);
            t3923 = (t2625 * 20.0_f32);
            t3924 = (t2626 * 20.0_f32);
            t3925 = (t2627 * 20.0_f32);
            t3926 = (t2641 * 6.0_f32);
            t3927 = (t2642 * 6.0_f32);
            t3928 = (t2643 * 6.0_f32);
            t3929 = other.get(4);
            t3930 = (t3929 - t3926);
            t3931 = other.get(8);
            t3932 = (t3931 - t3927);
            t3933 = other.get(12);
            t3934 = (t3933 - t3928);
            t3935 = (t3923 + t3930);
            t3936 = (t3924 + t3932);
            t3937 = (t3925 + t3934);
            t3938 = (t3935 - t3920);
            t3939 = (t3936 - t3921);
            t3940 = (t3937 - t3922);
            point(v, [t3938, t3939, t3940], 0.4000000059604645_f32, 1.0_f32);
            t3942 = (t2652 * 0.44999998807907104_f32);
            t3943 = (t2650 * 0.44999998807907104_f32);
            t3944 = (t2648 * 0.44999998807907104_f32);
            t3945 = (t2625 * 20.0_f32);
            t3946 = (t2626 * 20.0_f32);
            t3947 = (t2627 * 20.0_f32);
            t3948 = (t2641 * 6.0_f32);
            t3949 = (t2642 * 6.0_f32);
            t3950 = (t2643 * 6.0_f32);
            t3951 = other.get(4);
            t3952 = (t3948 + t3951);
            t3953 = other.get(8);
            t3954 = (t3949 + t3953);
            t3955 = other.get(12);
            t3956 = (t3950 + t3955);
            t3957 = (t3945 + t3952);
            t3958 = (t3946 + t3954);
            t3959 = (t3947 + t3956);
            t3960 = (t3957 - t3942);
            t3961 = (t3958 - t3943);
            t3962 = (t3959 - t3944);
            point(v, [t3960, t3961, t3962], 0.4000000059604645_f32, 1.0_f32);
        }
    }
}
fn kind_18(v: &mut ObjectRecord, other: &mut ObjectRecord, scratch: &mut V3) {
    let mut t3967: f32 = 0.0;
    let mut t3968: f32 = 0.0;
    let mut t3969: f32 = 0.0;
    let mut t3970: f32 = 0.0;
    let mut t3971: f32 = 0.0;
    let mut t3972: f32 = 0.0;
    let mut t3973: f32 = 0.0;
    let mut t3974: f32 = 0.0;
    let mut t3975: f32 = 0.0;
    let mut t3976: bool = false;
    let mut t3977: f32 = 0.0;
    let mut t3978: f32 = 0.0;
    let mut t3979: f32 = 0.0;
    let mut t3980: f32 = 0.0;
    let mut t3981: f32 = 0.0;
    let mut t3982: f32 = 0.0;
    let mut t3983: f32 = 0.0;
    let mut t3984: f32 = 0.0;
    let mut t3985: f32 = 0.0;
    let mut t3986: f32 = 0.0;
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
    let mut t4020: bool = false;
    let mut t4021: bool = false;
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
    let mut t4022: bool = false;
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
    let mut t4580: f32 = 0.0;
    let mut t4581: f32 = 0.0;
    let mut t4582: f32 = 0.0;
    let mut t4583: f32 = 0.0;
    let mut t4584: f32 = 0.0;
    let mut t4585: f32 = 0.0;
    let mut t4586: f32 = 0.0;
    let mut t4587: f32 = 0.0;
    let mut t4588: bool = false;
    let mut t4023: bool = false;
    let mut t4465: bool = false;
    let mut t4476: bool = false;
    let mut t4495: f32 = 0.0;
    let mut t4496: f32 = 0.0;
    let mut t4497: f32 = 0.0;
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
    let mut t4024: bool = false;
    let mut t4212: bool = false;
    let mut t4223: bool = false;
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
    let mut t4420: f32 = 0.0;
    let mut t4421: f32 = 0.0;
    let mut t4422: f32 = 0.0;
    let mut t4423: f32 = 0.0;
    let mut t4424: f32 = 0.0;
    let mut t4425: f32 = 0.0;
    let mut t4426: f32 = 0.0;
    let mut t4427: f32 = 0.0;
    let mut t4428: f32 = 0.0;
    let mut t4429: f32 = 0.0;
    let mut t4430: f32 = 0.0;
    let mut t4431: f32 = 0.0;
    let mut t4432: f32 = 0.0;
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
    let mut t4466: bool = false;
    let mut t4477: f32 = 0.0;
    let mut t4478: f32 = 0.0;
    let mut t4479: f32 = 0.0;
    let mut t4480: f32 = 0.0;
    let mut t4481: f32 = 0.0;
    let mut t4482: f32 = 0.0;
    let mut t4483: f32 = 0.0;
    let mut t4484: f32 = 0.0;
    let mut t4485: f32 = 0.0;
    let mut t4486: f32 = 0.0;
    let mut t4487: f32 = 0.0;
    let mut t4488: f32 = 0.0;
    let mut t4489: f32 = 0.0;
    let mut t4490: f32 = 0.0;
    let mut t4491: f32 = 0.0;
    let mut t4492: f32 = 0.0;
    let mut t4493: f32 = 0.0;
    let mut t4494: f32 = 0.0;
    let mut t4025: bool = false;
    let mut t4152: bool = false;
    let mut t4163: bool = false;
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
    let mut t4213: bool = false;
    let mut t4224: bool = false;
    let mut t4305: bool = false;
    let mut t4467: f32 = 0.0;
    let mut t4468: f32 = 0.0;
    let mut t4469: f32 = 0.0;
    let mut t4470: f32 = 0.0;
    let mut t4471: f32 = 0.0;
    let mut t4472: f32 = 0.0;
    let mut t4473: f32 = 0.0;
    let mut t4474: f32 = 0.0;
    let mut t4475: f32 = 0.0;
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
    let mut t4067: f32 = 0.0;
    let mut t4068: f32 = 0.0;
    let mut t4070: f32 = 0.0;
    let mut t4071: f32 = 0.0;
    let mut t4072: f32 = 0.0;
    let mut t4073: f32 = 0.0;
    let mut t4074: f32 = 0.0;
    let mut t4075: f32 = 0.0;
    let mut t4076: f32 = 0.0;
    let mut t4077: f32 = 0.0;
    let mut t4078: f32 = 0.0;
    let mut t4079: f32 = 0.0;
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
    let mut t4133: bool = false;
    let mut t4153: bool = false;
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
    let mut t4214: f32 = 0.0;
    let mut t4215: f32 = 0.0;
    let mut t4216: f32 = 0.0;
    let mut t4217: f32 = 0.0;
    let mut t4218: f32 = 0.0;
    let mut t4219: f32 = 0.0;
    let mut t4220: f32 = 0.0;
    let mut t4221: f32 = 0.0;
    let mut t4222: f32 = 0.0;
    let mut t4225: bool = false;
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
    let mut t4306: bool = false;
    let mut t4387: f32 = 0.0;
    let mut t4388: f32 = 0.0;
    let mut t4389: f32 = 0.0;
    let mut t4390: f32 = 0.0;
    let mut t4391: f32 = 0.0;
    let mut t4392: f32 = 0.0;
    let mut t4393: f32 = 0.0;
    let mut t4394: f32 = 0.0;
    let mut t4395: f32 = 0.0;
    let mut t4396: f32 = 0.0;
    let mut t4397: f32 = 0.0;
    let mut t4398: f32 = 0.0;
    let mut t4399: f32 = 0.0;
    let mut t4400: f32 = 0.0;
    let mut t4401: f32 = 0.0;
    let mut t4402: f32 = 0.0;
    let mut t4403: f32 = 0.0;
    let mut t4404: f32 = 0.0;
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
    let mut t4154: f32 = 0.0;
    let mut t4155: f32 = 0.0;
    let mut t4156: f32 = 0.0;
    let mut t4157: f32 = 0.0;
    let mut t4158: f32 = 0.0;
    let mut t4159: f32 = 0.0;
    let mut t4160: f32 = 0.0;
    let mut t4161: f32 = 0.0;
    let mut t4162: f32 = 0.0;
    let mut t4226: bool = false;
    let mut t4307: bool = false;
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
    let mut t4381: f32 = 0.0;
    let mut t4382: f32 = 0.0;
    let mut t4383: f32 = 0.0;
    let mut t4384: f32 = 0.0;
    let mut t4385: f32 = 0.0;
    let mut t4386: f32 = 0.0;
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
    let mut t4308: bool = false;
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
    t3967 = (v.vec(4)[0] - other.vec(4)[0]);
    t3968 = (v.vec(4)[1] - other.vec(4)[1]);
    t3969 = (v.vec(4)[2] - other.vec(4)[2]);
    t3970 = v.get(48);
    t3971 = (t3970 + 21.0_f32);
    t3972 = (t3967 * t3967);
    t3973 = (t3969 * t3969);
    t3974 = (t3971 * t3971);
    t3975 = (t3972 + t3973);
    t3976 = !(t3974 > t3975);
    if t3976 {
    } else {
        t3977 = other.get(16);
        t3978 = other.get(20);
        t3979 = other.get(24);
        scratch[0] = t3977;
        scratch[1] = t3978;
        scratch[2] = t3979;
        t3980 = (t3978 * 0.0_f32);
        t3981 = (t3977 * 0.0_f32);
        t3982 = (t3979 * 0.0_f32);
        t3983 = (t3979 - t3980);
        t3984 = (t3980 - t3977);
        t3985 = (t3981 - t3982);
        t3986 = (t3983 * t3983);
        t3987 = (t3985 * t3985);
        t3988 = (t3987 + t3986);
        t3989 = (t3984 * t3984);
        t3990 = (t3988 + t3989);
        t3991 = sqrt(t3990);
        t3992 = (t3991 + 0.0010000000474974513_f32);
        t3993 = (t3983 / t3992);
        t3994 = (t3985 / t3992);
        t3995 = (t3984 / t3992);
        t3996 = (t3993 * t3978);
        t3997 = (t3993 * t3979);
        t3998 = (t3995 * t3978);
        t3999 = (t3994 * t3977);
        t4000 = (t3999 - t3996);
        t4001 = (t3995 * t3977);
        t4002 = (t3997 - t4001);
        t4003 = (t3994 * t3979);
        t4004 = (t3998 - t4003);
        t4005 = (t3968 * t3994);
        t4006 = (t3967 * t3993);
        t4007 = (t4005 + t4006);
        t4008 = (t3969 * t3995);
        t4009 = (t3968 * t4002);
        t4010 = (t4007 + t4008);
        t4011 = (t3967 * t4004);
        t4012 = (t4009 + t4011);
        t4013 = (t3969 * t4000);
        t4014 = (t4012 + t4013);
        t4015 = (t3968 * t3978);
        t4016 = (t3969 * t3979);
        t4017 = (t3967 * t3977);
        t4018 = (t4017 + t4015);
        t4019 = (t4018 + t4016);
        t4020 = !(t4019 > 20.0_f32);
        if t4020 {
            t4021 = !(t4019 > 16.0_f32);
            if t4021 {
                t4022 = !(t4019 > 8.0_f32);
                if t4022 {
                    t4023 = !(t4019 > -8.0_f32);
                    if t4023 {
                        t4024 = !(t4019 > -16.0_f32);
                        if t4024 {
                            t4025 = !(t4019 > -20.0_f32);
                            if t4025 {
                                t4026 = (t4004 * 0.44999998807907104_f32);
                                t4027 = (t4002 * 0.44999998807907104_f32);
                                t4028 = (t4000 * 0.44999998807907104_f32);
                                t4029 = (t3977 * 20.0_f32);
                                t4030 = (t3978 * 20.0_f32);
                                t4031 = (t3979 * 20.0_f32);
                                t4032 = (t3993 * 6.0_f32);
                                t4033 = (t3994 * 6.0_f32);
                                t4034 = (t3995 * 6.0_f32);
                                t4035 = other.get(4);
                                t4036 = (t4035 - t4032);
                                t4037 = other.get(8);
                                t4038 = (t4037 - t4033);
                                t4039 = other.get(12);
                                t4040 = (t4039 - t4034);
                                t4041 = (t4036 - t4029);
                                t4042 = (t4038 - t4030);
                                t4043 = (t4040 - t4031);
                                t4044 = (t4041 - t4026);
                                t4045 = (t4042 - t4027);
                                t4046 = (t4043 - t4028);
                                point(v, [t4044, t4045, t4046], 0.4000000059604645_f32, 1.0_f32);
                                t4048 = (t4004 * 0.44999998807907104_f32);
                                t4049 = (t4002 * 0.44999998807907104_f32);
                                t4050 = (t4000 * 0.44999998807907104_f32);
                                t4051 = (t3977 * 20.0_f32);
                                t4052 = (t3978 * 20.0_f32);
                                t4053 = (t3979 * 20.0_f32);
                                t4054 = (t3993 * 6.0_f32);
                                t4055 = (t3994 * 6.0_f32);
                                t4056 = (t3995 * 6.0_f32);
                                t4057 = other.get(4);
                                t4058 = (t4054 + t4057);
                                t4059 = other.get(8);
                                t4060 = (t4055 + t4059);
                                t4061 = other.get(12);
                                t4062 = (t4056 + t4061);
                                t4063 = (t4058 - t4051);
                                t4064 = (t4060 - t4052);
                                t4065 = (t4062 - t4053);
                                t4066 = (t4063 - t4048);
                                t4067 = (t4064 - t4049);
                                t4068 = (t4065 - t4050);
                                point(v, [t4066, t4067, t4068], 0.4000000059604645_f32, 1.0_f32);
                            } else {
                                t4070 = (t3977 * 8.0_f32);
                                t4071 = (t3978 * 8.0_f32);
                                t4072 = (t3979 * 8.0_f32);
                                t4073 = (t4004 * 3.0_f32);
                                t4074 = (t4002 * 3.0_f32);
                                t4075 = (t4000 * 3.0_f32);
                                t4076 = (t4070 + t4073);
                                t4077 = (t4071 + t4074);
                                t4078 = (t4072 + t4075);
                                t4079 = (t4004 * 0.800000011920929_f32);
                                t4080 = (t4002 * 0.800000011920929_f32);
                                t4081 = (t4000 * 0.800000011920929_f32);
                                t4082 = (t3977 * 16.0_f32);
                                t4083 = (t3978 * 16.0_f32);
                                t4084 = (t3979 * 16.0_f32);
                                t4085 = (t3993 * 6.0_f32);
                                t4086 = (t3994 * 6.0_f32);
                                t4087 = (t3995 * 6.0_f32);
                                t4088 = other.get(4);
                                t4089 = (t4088 - t4085);
                                t4090 = other.get(8);
                                t4091 = (t4090 - t4086);
                                t4092 = other.get(12);
                                t4093 = (t4092 - t4087);
                                t4094 = (t4089 - t4082);
                                t4095 = (t4091 - t4083);
                                t4096 = (t4093 - t4084);
                                t4097 = (t4079 + t4094);
                                t4098 = (t4080 + t4095);
                                t4099 = (t4081 + t4096);
                                line(
                                    v,
                                    [t4097, t4098, t4099],
                                    [t4076, t4077, t4078],
                                    0.4000000059604645_f32,
                                );
                                t4100 = (t3977 * 8.0_f32);
                                t4101 = (t3978 * 8.0_f32);
                                t4102 = (t3979 * 8.0_f32);
                                t4103 = (t4004 * 3.0_f32);
                                t4104 = (t4002 * 3.0_f32);
                                t4105 = (t4000 * 3.0_f32);
                                t4106 = (t4100 + t4103);
                                t4107 = (t4101 + t4104);
                                t4108 = (t4102 + t4105);
                                t4109 = (t4004 * 0.800000011920929_f32);
                                t4110 = (t4002 * 0.800000011920929_f32);
                                t4111 = (t4000 * 0.800000011920929_f32);
                                t4112 = (t3977 * 16.0_f32);
                                t4113 = (t3978 * 16.0_f32);
                                t4114 = (t3979 * 16.0_f32);
                                t4115 = (t3993 * 6.0_f32);
                                t4116 = (t3994 * 6.0_f32);
                                t4117 = (t3995 * 6.0_f32);
                                t4118 = other.get(4);
                                t4119 = (t4115 + t4118);
                                t4120 = other.get(8);
                                t4121 = (t4116 + t4120);
                                t4122 = other.get(12);
                                t4123 = (t4117 + t4122);
                                t4124 = (t4119 - t4112);
                                t4125 = (t4121 - t4113);
                                t4126 = (t4123 - t4114);
                                t4127 = (t4109 + t4124);
                                t4128 = (t4110 + t4125);
                                t4129 = (t4111 + t4126);
                                line(
                                    v,
                                    [t4127, t4128, t4129],
                                    [t4106, t4107, t4108],
                                    0.4000000059604645_f32,
                                );
                                t4130 = (t4019 + 16.0_f32);
                                t4131 = (t4130 * 0.3125_f32);
                                t4132 = (t4014 - t4131);
                                t4133 = !(0.800000011920929_f32 > t4132);
                                if t4133 {
                                } else {
                                    t4134 = (t3993 * 6.0_f32);
                                    t4135 = (t3994 * 6.0_f32);
                                    t4136 = (t3995 * 6.0_f32);
                                    t4137 = other.get(4);
                                    t4138 = (t4134 + t4137);
                                    t4139 = other.get(8);
                                    t4140 = (t4135 + t4139);
                                    t4141 = other.get(12);
                                    t4142 = (t4136 + t4141);
                                    plane(
                                        v,
                                        [t4138, t4140, t4142],
                                        [t3993, t3994, t3995],
                                        0.4000000059604645_f32,
                                    );
                                    t4143 = (t3993 * 6.0_f32);
                                    t4144 = (t3994 * 6.0_f32);
                                    t4145 = (t3995 * 6.0_f32);
                                    t4146 = other.get(4);
                                    t4147 = (t4146 - t4143);
                                    t4148 = other.get(8);
                                    t4149 = (t4148 - t4144);
                                    t4150 = other.get(12);
                                    t4151 = (t4150 - t4145);
                                    plane(
                                        v,
                                        [t4147, t4149, t4151],
                                        [t3993, t3994, t3995],
                                        0.4000000059604645_f32,
                                    );
                                }
                            }
                        } else {
                            t4152 = !(6.0_f32 > t4010);
                            if t4152 {
                            } else {
                                t4153 = !(t4010 > -6.0_f32);
                                if t4153 {
                                } else {
                                    t4154 = (t4004 * 0.25_f32);
                                    t4155 = (t4002 * 0.25_f32);
                                    t4156 = (t4000 * 0.25_f32);
                                    t4157 = other.get(4);
                                    t4158 = (t4157 - t4154);
                                    t4159 = other.get(8);
                                    t4160 = (t4159 - t4155);
                                    t4161 = other.get(12);
                                    t4162 = (t4161 - t4156);
                                    plane(
                                        v,
                                        [t4158, t4160, t4162],
                                        [t4004, t4002, t4000],
                                        0.25_f32,
                                    );
                                }
                            }
                            t4163 = !(0.800000011920929_f32 > t4014);
                            if t4163 {
                            } else {
                                t4164 = (t3993 * 6.0_f32);
                                t4165 = (t3994 * 6.0_f32);
                                t4166 = (t3995 * 6.0_f32);
                                t4167 = other.get(4);
                                t4168 = (t4164 + t4167);
                                t4169 = other.get(8);
                                t4170 = (t4165 + t4169);
                                t4171 = other.get(12);
                                t4172 = (t4166 + t4171);
                                plane(
                                    v,
                                    [t4168, t4170, t4172],
                                    [t3993, t3994, t3995],
                                    0.4000000059604645_f32,
                                );
                                t4173 = (t3993 * 6.0_f32);
                                t4174 = (t3994 * 6.0_f32);
                                t4175 = (t3995 * 6.0_f32);
                                t4176 = other.get(4);
                                t4177 = (t4176 - t4173);
                                t4178 = other.get(8);
                                t4179 = (t4178 - t4174);
                                t4180 = other.get(12);
                                t4181 = (t4180 - t4175);
                                plane(
                                    v,
                                    [t4177, t4179, t4181],
                                    [t3993, t3994, t3995],
                                    0.4000000059604645_f32,
                                );
                            }
                            t4182 = (t4004 * 0.800000011920929_f32);
                            t4183 = (t4002 * 0.800000011920929_f32);
                            t4184 = (t4000 * 0.800000011920929_f32);
                            t4185 = (t3993 * 6.0_f32);
                            t4186 = (t3994 * 6.0_f32);
                            t4187 = (t3995 * 6.0_f32);
                            t4188 = other.get(4);
                            t4189 = (t4188 - t4185);
                            t4190 = other.get(8);
                            t4191 = (t4190 - t4186);
                            t4192 = other.get(12);
                            t4193 = (t4192 - t4187);
                            t4194 = (t4182 + t4189);
                            t4195 = (t4183 + t4191);
                            t4196 = (t4184 + t4193);
                            line(
                                v,
                                [t4194, t4195, t4196],
                                [t3977, t3978, t3979],
                                0.4000000059604645_f32,
                            );
                            t4197 = (t4004 * 0.800000011920929_f32);
                            t4198 = (t4002 * 0.800000011920929_f32);
                            t4199 = (t4000 * 0.800000011920929_f32);
                            t4200 = (t3993 * 6.0_f32);
                            t4201 = (t3994 * 6.0_f32);
                            t4202 = (t3995 * 6.0_f32);
                            t4203 = other.get(4);
                            t4204 = (t4200 + t4203);
                            t4205 = other.get(8);
                            t4206 = (t4201 + t4205);
                            t4207 = other.get(12);
                            t4208 = (t4202 + t4207);
                            t4209 = (t4197 + t4204);
                            t4210 = (t4198 + t4206);
                            t4211 = (t4199 + t4208);
                            line(
                                v,
                                [t4209, t4210, t4211],
                                [t3977, t3978, t3979],
                                0.4000000059604645_f32,
                            );
                        }
                    } else {
                        t4212 = !(6.0_f32 > t4010);
                        if t4212 {
                        } else {
                            t4213 = !(t4010 > -6.0_f32);
                            if t4213 {
                            } else {
                                t4214 = (t4004 * 0.25_f32);
                                t4215 = (t4002 * 0.25_f32);
                                t4216 = (t4000 * 0.25_f32);
                                t4217 = other.get(4);
                                t4218 = (t4217 - t4214);
                                t4219 = other.get(8);
                                t4220 = (t4219 - t4215);
                                t4221 = other.get(12);
                                t4222 = (t4221 - t4216);
                                plane(v, [t4218, t4220, t4222], [t4004, t4002, t4000], 0.25_f32);
                            }
                        }
                        t4223 = !(0.800000011920929_f32 > t4014);
                        if t4223 {
                            t4224 = !(-0.5_f32 > t4014);
                            if t4224 {
                            } else {
                                t4225 = !(t4010 > -6.0_f32);
                                if t4225 {
                                } else {
                                    t4226 = !(6.0_f32 > t4010);
                                    if t4226 {
                                    } else {
                                        t4227 = (t3977 * 8.0_f32);
                                        t4228 = (t3978 * 8.0_f32);
                                        t4229 = (t3979 * 8.0_f32);
                                        t4230 = other.get(4);
                                        t4231 = (t4227 + t4230);
                                        t4232 = other.get(8);
                                        t4233 = (t4228 + t4232);
                                        t4234 = other.get(12);
                                        t4235 = (t4229 + t4234);
                                        plane(
                                            v,
                                            [t4231, t4233, t4235],
                                            [t3977, t3978, t3979],
                                            0.4000000059604645_f32,
                                        );
                                        t4236 = (t3977 * 8.0_f32);
                                        t4237 = (t3978 * 8.0_f32);
                                        t4238 = (t3979 * 8.0_f32);
                                        t4239 = other.get(4);
                                        t4240 = (t4239 - t4236);
                                        t4241 = other.get(8);
                                        t4242 = (t4241 - t4237);
                                        t4243 = other.get(12);
                                        t4244 = (t4243 - t4238);
                                        plane(
                                            v,
                                            [t4240, t4242, t4244],
                                            [t3977, t3978, t3979],
                                            0.4000000059604645_f32,
                                        );
                                    }
                                }
                                t4245 = (t3977 * 8.0_f32);
                                t4246 = (t3978 * 8.0_f32);
                                t4247 = (t3979 * 8.0_f32);
                                t4248 = (t3993 * 6.0_f32);
                                t4249 = (t3994 * 6.0_f32);
                                t4250 = (t3995 * 6.0_f32);
                                t4251 = other.get(4);
                                t4252 = (t4251 - t4248);
                                t4253 = other.get(8);
                                t4254 = (t4253 - t4249);
                                t4255 = other.get(12);
                                t4256 = (t4255 - t4250);
                                t4257 = (t4245 + t4252);
                                t4258 = (t4246 + t4254);
                                t4259 = (t4247 + t4256);
                                line(
                                    v,
                                    [t4257, t4258, t4259],
                                    [t4004, t4002, t4000],
                                    0.4000000059604645_f32,
                                );
                                t4260 = (t3977 * 8.0_f32);
                                t4261 = (t3978 * 8.0_f32);
                                t4262 = (t3979 * 8.0_f32);
                                t4263 = (t3993 * 6.0_f32);
                                t4264 = (t3994 * 6.0_f32);
                                t4265 = (t3995 * 6.0_f32);
                                t4266 = other.get(4);
                                t4267 = (t4263 + t4266);
                                t4268 = other.get(8);
                                t4269 = (t4264 + t4268);
                                t4270 = other.get(12);
                                t4271 = (t4265 + t4270);
                                t4272 = (t4260 + t4267);
                                t4273 = (t4261 + t4269);
                                t4274 = (t4262 + t4271);
                                line(
                                    v,
                                    [t4272, t4273, t4274],
                                    [t4004, t4002, t4000],
                                    0.4000000059604645_f32,
                                );
                                t4275 = (t3977 * 8.0_f32);
                                t4276 = (t3978 * 8.0_f32);
                                t4277 = (t3979 * 8.0_f32);
                                t4278 = (t3993 * 6.0_f32);
                                t4279 = (t3994 * 6.0_f32);
                                t4280 = (t3995 * 6.0_f32);
                                t4281 = other.get(4);
                                t4282 = (t4281 - t4278);
                                t4283 = other.get(8);
                                t4284 = (t4283 - t4279);
                                t4285 = other.get(12);
                                t4286 = (t4285 - t4280);
                                t4287 = (t4282 - t4275);
                                t4288 = (t4284 - t4276);
                                t4289 = (t4286 - t4277);
                                line(
                                    v,
                                    [t4287, t4288, t4289],
                                    [t4004, t4002, t4000],
                                    0.4000000059604645_f32,
                                );
                                t4290 = (t3977 * 8.0_f32);
                                t4291 = (t3978 * 8.0_f32);
                                t4292 = (t3979 * 8.0_f32);
                                t4293 = (t3993 * 6.0_f32);
                                t4294 = (t3994 * 6.0_f32);
                                t4295 = (t3995 * 6.0_f32);
                                t4296 = other.get(4);
                                t4297 = (t4293 + t4296);
                                t4298 = other.get(8);
                                t4299 = (t4294 + t4298);
                                t4300 = other.get(12);
                                t4301 = (t4295 + t4300);
                                t4302 = (t4297 - t4290);
                                t4303 = (t4299 - t4291);
                                t4304 = (t4301 - t4292);
                                line(
                                    v,
                                    [t4302, t4303, t4304],
                                    [t4004, t4002, t4000],
                                    0.4000000059604645_f32,
                                );
                            }
                        } else {
                            t4305 = !(t4014 > -0.10000000149011612_f32);
                            if t4305 {
                                t4306 = !(-0.5_f32 > t4014);
                                if t4306 {
                                } else {
                                    t4307 = !(t4010 > -6.0_f32);
                                    if t4307 {
                                    } else {
                                        t4308 = !(6.0_f32 > t4010);
                                        if t4308 {
                                        } else {
                                            t4309 = (t3977 * 8.0_f32);
                                            t4310 = (t3978 * 8.0_f32);
                                            t4311 = (t3979 * 8.0_f32);
                                            t4312 = other.get(4);
                                            t4313 = (t4309 + t4312);
                                            t4314 = other.get(8);
                                            t4315 = (t4310 + t4314);
                                            t4316 = other.get(12);
                                            t4317 = (t4311 + t4316);
                                            plane(
                                                v,
                                                [t4313, t4315, t4317],
                                                [t3977, t3978, t3979],
                                                0.4000000059604645_f32,
                                            );
                                            t4318 = (t3977 * 8.0_f32);
                                            t4319 = (t3978 * 8.0_f32);
                                            t4320 = (t3979 * 8.0_f32);
                                            t4321 = other.get(4);
                                            t4322 = (t4321 - t4318);
                                            t4323 = other.get(8);
                                            t4324 = (t4323 - t4319);
                                            t4325 = other.get(12);
                                            t4326 = (t4325 - t4320);
                                            plane(
                                                v,
                                                [t4322, t4324, t4326],
                                                [t3977, t3978, t3979],
                                                0.4000000059604645_f32,
                                            );
                                        }
                                    }
                                    t4327 = (t3977 * 8.0_f32);
                                    t4328 = (t3978 * 8.0_f32);
                                    t4329 = (t3979 * 8.0_f32);
                                    t4330 = (t3993 * 6.0_f32);
                                    t4331 = (t3994 * 6.0_f32);
                                    t4332 = (t3995 * 6.0_f32);
                                    t4333 = other.get(4);
                                    t4334 = (t4333 - t4330);
                                    t4335 = other.get(8);
                                    t4336 = (t4335 - t4331);
                                    t4337 = other.get(12);
                                    t4338 = (t4337 - t4332);
                                    t4339 = (t4327 + t4334);
                                    t4340 = (t4328 + t4336);
                                    t4341 = (t4329 + t4338);
                                    line(
                                        v,
                                        [t4339, t4340, t4341],
                                        [t4004, t4002, t4000],
                                        0.4000000059604645_f32,
                                    );
                                    t4342 = (t3977 * 8.0_f32);
                                    t4343 = (t3978 * 8.0_f32);
                                    t4344 = (t3979 * 8.0_f32);
                                    t4345 = (t3993 * 6.0_f32);
                                    t4346 = (t3994 * 6.0_f32);
                                    t4347 = (t3995 * 6.0_f32);
                                    t4348 = other.get(4);
                                    t4349 = (t4345 + t4348);
                                    t4350 = other.get(8);
                                    t4351 = (t4346 + t4350);
                                    t4352 = other.get(12);
                                    t4353 = (t4347 + t4352);
                                    t4354 = (t4342 + t4349);
                                    t4355 = (t4343 + t4351);
                                    t4356 = (t4344 + t4353);
                                    line(
                                        v,
                                        [t4354, t4355, t4356],
                                        [t4004, t4002, t4000],
                                        0.4000000059604645_f32,
                                    );
                                    t4357 = (t3977 * 8.0_f32);
                                    t4358 = (t3978 * 8.0_f32);
                                    t4359 = (t3979 * 8.0_f32);
                                    t4360 = (t3993 * 6.0_f32);
                                    t4361 = (t3994 * 6.0_f32);
                                    t4362 = (t3995 * 6.0_f32);
                                    t4363 = other.get(4);
                                    t4364 = (t4363 - t4360);
                                    t4365 = other.get(8);
                                    t4366 = (t4365 - t4361);
                                    t4367 = other.get(12);
                                    t4368 = (t4367 - t4362);
                                    t4369 = (t4364 - t4357);
                                    t4370 = (t4366 - t4358);
                                    t4371 = (t4368 - t4359);
                                    line(
                                        v,
                                        [t4369, t4370, t4371],
                                        [t4004, t4002, t4000],
                                        0.4000000059604645_f32,
                                    );
                                    t4372 = (t3977 * 8.0_f32);
                                    t4373 = (t3978 * 8.0_f32);
                                    t4374 = (t3979 * 8.0_f32);
                                    t4375 = (t3993 * 6.0_f32);
                                    t4376 = (t3994 * 6.0_f32);
                                    t4377 = (t3995 * 6.0_f32);
                                    t4378 = other.get(4);
                                    t4379 = (t4375 + t4378);
                                    t4380 = other.get(8);
                                    t4381 = (t4376 + t4380);
                                    t4382 = other.get(12);
                                    t4383 = (t4377 + t4382);
                                    t4384 = (t4379 - t4372);
                                    t4385 = (t4381 - t4373);
                                    t4386 = (t4383 - t4374);
                                    line(
                                        v,
                                        [t4384, t4385, t4386],
                                        [t4004, t4002, t4000],
                                        0.4000000059604645_f32,
                                    );
                                }
                            } else {
                                t4387 = (t3993 * 6.0_f32);
                                t4388 = (t3994 * 6.0_f32);
                                t4389 = (t3995 * 6.0_f32);
                                t4390 = other.get(4);
                                t4391 = (t4387 + t4390);
                                t4392 = other.get(8);
                                t4393 = (t4388 + t4392);
                                t4394 = other.get(12);
                                t4395 = (t4389 + t4394);
                                plane(
                                    v,
                                    [t4391, t4393, t4395],
                                    [t3993, t3994, t3995],
                                    0.4000000059604645_f32,
                                );
                                t4396 = (t3993 * 6.0_f32);
                                t4397 = (t3994 * 6.0_f32);
                                t4398 = (t3995 * 6.0_f32);
                                t4399 = other.get(4);
                                t4400 = (t4399 - t4396);
                                t4401 = other.get(8);
                                t4402 = (t4401 - t4397);
                                t4403 = other.get(12);
                                t4404 = (t4403 - t4398);
                                plane(
                                    v,
                                    [t4400, t4402, t4404],
                                    [t3993, t3994, t3995],
                                    0.4000000059604645_f32,
                                );
                            }
                        }
                        t4405 = (t4004 * 0.800000011920929_f32);
                        t4406 = (t4002 * 0.800000011920929_f32);
                        t4407 = (t4000 * 0.800000011920929_f32);
                        t4408 = (t3993 * 6.0_f32);
                        t4409 = (t3994 * 6.0_f32);
                        t4410 = (t3995 * 6.0_f32);
                        t4411 = other.get(4);
                        t4412 = (t4411 - t4408);
                        t4413 = other.get(8);
                        t4414 = (t4413 - t4409);
                        t4415 = other.get(12);
                        t4416 = (t4415 - t4410);
                        t4417 = (t4405 + t4412);
                        t4418 = (t4406 + t4414);
                        t4419 = (t4407 + t4416);
                        line(
                            v,
                            [t4417, t4418, t4419],
                            [t3977, t3978, t3979],
                            0.4000000059604645_f32,
                        );
                        t4420 = (t4004 * 0.800000011920929_f32);
                        t4421 = (t4002 * 0.800000011920929_f32);
                        t4422 = (t4000 * 0.800000011920929_f32);
                        t4423 = (t3993 * 6.0_f32);
                        t4424 = (t3994 * 6.0_f32);
                        t4425 = (t3995 * 6.0_f32);
                        t4426 = other.get(4);
                        t4427 = (t4423 + t4426);
                        t4428 = other.get(8);
                        t4429 = (t4424 + t4428);
                        t4430 = other.get(12);
                        t4431 = (t4425 + t4430);
                        t4432 = (t4420 + t4427);
                        t4433 = (t4421 + t4429);
                        t4434 = (t4422 + t4431);
                        line(
                            v,
                            [t4432, t4433, t4434],
                            [t3977, t3978, t3979],
                            0.4000000059604645_f32,
                        );
                        t4435 = (t4004 * 0.10000000149011612_f32);
                        t4436 = (t4002 * 0.10000000149011612_f32);
                        t4437 = (t4000 * 0.10000000149011612_f32);
                        t4438 = (t3993 * 6.0_f32);
                        t4439 = (t3994 * 6.0_f32);
                        t4440 = (t3995 * 6.0_f32);
                        t4441 = other.get(4);
                        t4442 = (t4441 - t4438);
                        t4443 = other.get(8);
                        t4444 = (t4443 - t4439);
                        t4445 = other.get(12);
                        t4446 = (t4445 - t4440);
                        t4447 = (t4442 - t4435);
                        t4448 = (t4444 - t4436);
                        t4449 = (t4446 - t4437);
                        line(
                            v,
                            [t4447, t4448, t4449],
                            [t3977, t3978, t3979],
                            0.4000000059604645_f32,
                        );
                        t4450 = (t4004 * 0.10000000149011612_f32);
                        t4451 = (t4002 * 0.10000000149011612_f32);
                        t4452 = (t4000 * 0.10000000149011612_f32);
                        t4453 = (t3993 * 6.0_f32);
                        t4454 = (t3994 * 6.0_f32);
                        t4455 = (t3995 * 6.0_f32);
                        t4456 = other.get(4);
                        t4457 = (t4453 + t4456);
                        t4458 = other.get(8);
                        t4459 = (t4454 + t4458);
                        t4460 = other.get(12);
                        t4461 = (t4455 + t4460);
                        t4462 = (t4457 - t4450);
                        t4463 = (t4459 - t4451);
                        t4464 = (t4461 - t4452);
                        line(
                            v,
                            [t4462, t4463, t4464],
                            [t3977, t3978, t3979],
                            0.4000000059604645_f32,
                        );
                    }
                } else {
                    t4465 = !(6.0_f32 > t4010);
                    if t4465 {
                    } else {
                        t4466 = !(t4010 > -6.0_f32);
                        if t4466 {
                        } else {
                            t4467 = (t4004 * 0.25_f32);
                            t4468 = (t4002 * 0.25_f32);
                            t4469 = (t4000 * 0.25_f32);
                            t4470 = other.get(4);
                            t4471 = (t4470 - t4467);
                            t4472 = other.get(8);
                            t4473 = (t4472 - t4468);
                            t4474 = other.get(12);
                            t4475 = (t4474 - t4469);
                            plane(v, [t4471, t4473, t4475], [t4004, t4002, t4000], 0.25_f32);
                        }
                    }
                    t4476 = !(0.800000011920929_f32 > t4014);
                    if t4476 {
                    } else {
                        t4477 = (t3993 * 6.0_f32);
                        t4478 = (t3994 * 6.0_f32);
                        t4479 = (t3995 * 6.0_f32);
                        t4480 = other.get(4);
                        t4481 = (t4477 + t4480);
                        t4482 = other.get(8);
                        t4483 = (t4478 + t4482);
                        t4484 = other.get(12);
                        t4485 = (t4479 + t4484);
                        plane(
                            v,
                            [t4481, t4483, t4485],
                            [t3993, t3994, t3995],
                            0.4000000059604645_f32,
                        );
                        t4486 = (t3993 * 6.0_f32);
                        t4487 = (t3994 * 6.0_f32);
                        t4488 = (t3995 * 6.0_f32);
                        t4489 = other.get(4);
                        t4490 = (t4489 - t4486);
                        t4491 = other.get(8);
                        t4492 = (t4491 - t4487);
                        t4493 = other.get(12);
                        t4494 = (t4493 - t4488);
                        plane(
                            v,
                            [t4490, t4492, t4494],
                            [t3993, t3994, t3995],
                            0.4000000059604645_f32,
                        );
                    }
                    t4495 = (t4004 * 0.800000011920929_f32);
                    t4496 = (t4002 * 0.800000011920929_f32);
                    t4497 = (t4000 * 0.800000011920929_f32);
                    t4498 = (t3993 * 6.0_f32);
                    t4499 = (t3994 * 6.0_f32);
                    t4500 = (t3995 * 6.0_f32);
                    t4501 = other.get(4);
                    t4502 = (t4501 - t4498);
                    t4503 = other.get(8);
                    t4504 = (t4503 - t4499);
                    t4505 = other.get(12);
                    t4506 = (t4505 - t4500);
                    t4507 = (t4495 + t4502);
                    t4508 = (t4496 + t4504);
                    t4509 = (t4497 + t4506);
                    line(
                        v,
                        [t4507, t4508, t4509],
                        [t3977, t3978, t3979],
                        0.4000000059604645_f32,
                    );
                    t4510 = (t4004 * 0.800000011920929_f32);
                    t4511 = (t4002 * 0.800000011920929_f32);
                    t4512 = (t4000 * 0.800000011920929_f32);
                    t4513 = (t3993 * 6.0_f32);
                    t4514 = (t3994 * 6.0_f32);
                    t4515 = (t3995 * 6.0_f32);
                    t4516 = other.get(4);
                    t4517 = (t4513 + t4516);
                    t4518 = other.get(8);
                    t4519 = (t4514 + t4518);
                    t4520 = other.get(12);
                    t4521 = (t4515 + t4520);
                    t4522 = (t4510 + t4517);
                    t4523 = (t4511 + t4519);
                    t4524 = (t4512 + t4521);
                    line(
                        v,
                        [t4522, t4523, t4524],
                        [t3977, t3978, t3979],
                        0.4000000059604645_f32,
                    );
                }
            } else {
                t4525 = (t3977 * 8.0_f32);
                t4526 = (t3978 * 8.0_f32);
                t4527 = (t3979 * 8.0_f32);
                t4528 = (t4004 * 3.0_f32);
                t4529 = (t4002 * 3.0_f32);
                t4530 = (t4000 * 3.0_f32);
                t4531 = (t4528 - t4525);
                t4532 = (t4529 - t4526);
                t4533 = (t4530 - t4527);
                t4534 = (t4004 * 0.800000011920929_f32);
                t4535 = (t4002 * 0.800000011920929_f32);
                t4536 = (t4000 * 0.800000011920929_f32);
                t4537 = (t3977 * 16.0_f32);
                t4538 = (t3978 * 16.0_f32);
                t4539 = (t3979 * 16.0_f32);
                t4540 = (t3993 * 6.0_f32);
                t4541 = (t3994 * 6.0_f32);
                t4542 = (t3995 * 6.0_f32);
                t4543 = other.get(4);
                t4544 = (t4543 - t4540);
                t4545 = other.get(8);
                t4546 = (t4545 - t4541);
                t4547 = other.get(12);
                t4548 = (t4547 - t4542);
                t4549 = (t4537 + t4544);
                t4550 = (t4538 + t4546);
                t4551 = (t4539 + t4548);
                t4552 = (t4534 + t4549);
                t4553 = (t4535 + t4550);
                t4554 = (t4536 + t4551);
                line(
                    v,
                    [t4552, t4553, t4554],
                    [t4531, t4532, t4533],
                    0.4000000059604645_f32,
                );
                t4555 = (t3977 * 8.0_f32);
                t4556 = (t3978 * 8.0_f32);
                t4557 = (t3979 * 8.0_f32);
                t4558 = (t4004 * 3.0_f32);
                t4559 = (t4002 * 3.0_f32);
                t4560 = (t4000 * 3.0_f32);
                t4561 = (t4558 - t4555);
                t4562 = (t4559 - t4556);
                t4563 = (t4560 - t4557);
                t4564 = (t4004 * 0.800000011920929_f32);
                t4565 = (t4002 * 0.800000011920929_f32);
                t4566 = (t4000 * 0.800000011920929_f32);
                t4567 = (t3977 * 16.0_f32);
                t4568 = (t3978 * 16.0_f32);
                t4569 = (t3979 * 16.0_f32);
                t4570 = (t3993 * 6.0_f32);
                t4571 = (t3994 * 6.0_f32);
                t4572 = (t3995 * 6.0_f32);
                t4573 = other.get(4);
                t4574 = (t4570 + t4573);
                t4575 = other.get(8);
                t4576 = (t4571 + t4575);
                t4577 = other.get(12);
                t4578 = (t4572 + t4577);
                t4579 = (t4567 + t4574);
                t4580 = (t4568 + t4576);
                t4581 = (t4569 + t4578);
                t4582 = (t4564 + t4579);
                t4583 = (t4565 + t4580);
                t4584 = (t4566 + t4581);
                line(
                    v,
                    [t4582, t4583, t4584],
                    [t4561, t4562, t4563],
                    0.4000000059604645_f32,
                );
                t4585 = (t4019 - 16.0_f32);
                t4586 = (t4585 * 0.3125_f32);
                t4587 = (t4586 + t4014);
                t4588 = !(0.800000011920929_f32 > t4587);
                if t4588 {
                } else {
                    t4589 = (t3993 * 6.0_f32);
                    t4590 = (t3994 * 6.0_f32);
                    t4591 = (t3995 * 6.0_f32);
                    t4592 = other.get(4);
                    t4593 = (t4589 + t4592);
                    t4594 = other.get(8);
                    t4595 = (t4590 + t4594);
                    t4596 = other.get(12);
                    t4597 = (t4591 + t4596);
                    plane(
                        v,
                        [t4593, t4595, t4597],
                        [t3993, t3994, t3995],
                        0.4000000059604645_f32,
                    );
                    t4598 = (t3993 * 6.0_f32);
                    t4599 = (t3994 * 6.0_f32);
                    t4600 = (t3995 * 6.0_f32);
                    t4601 = other.get(4);
                    t4602 = (t4601 - t4598);
                    t4603 = other.get(8);
                    t4604 = (t4603 - t4599);
                    t4605 = other.get(12);
                    t4606 = (t4605 - t4600);
                    plane(
                        v,
                        [t4602, t4604, t4606],
                        [t3993, t3994, t3995],
                        0.4000000059604645_f32,
                    );
                }
            }
        } else {
            t4607 = (t4004 * 0.44999998807907104_f32);
            t4608 = (t4002 * 0.44999998807907104_f32);
            t4609 = (t4000 * 0.44999998807907104_f32);
            t4610 = (t3977 * 20.0_f32);
            t4611 = (t3978 * 20.0_f32);
            t4612 = (t3979 * 20.0_f32);
            t4613 = (t3993 * 6.0_f32);
            t4614 = (t3994 * 6.0_f32);
            t4615 = (t3995 * 6.0_f32);
            t4616 = other.get(4);
            t4617 = (t4616 - t4613);
            t4618 = other.get(8);
            t4619 = (t4618 - t4614);
            t4620 = other.get(12);
            t4621 = (t4620 - t4615);
            t4622 = (t4610 + t4617);
            t4623 = (t4611 + t4619);
            t4624 = (t4612 + t4621);
            t4625 = (t4622 - t4607);
            t4626 = (t4623 - t4608);
            t4627 = (t4624 - t4609);
            point(v, [t4625, t4626, t4627], 0.4000000059604645_f32, 1.0_f32);
            t4629 = (t4004 * 0.44999998807907104_f32);
            t4630 = (t4002 * 0.44999998807907104_f32);
            t4631 = (t4000 * 0.44999998807907104_f32);
            t4632 = (t3977 * 20.0_f32);
            t4633 = (t3978 * 20.0_f32);
            t4634 = (t3979 * 20.0_f32);
            t4635 = (t3993 * 6.0_f32);
            t4636 = (t3994 * 6.0_f32);
            t4637 = (t3995 * 6.0_f32);
            t4638 = other.get(4);
            t4639 = (t4635 + t4638);
            t4640 = other.get(8);
            t4641 = (t4636 + t4640);
            t4642 = other.get(12);
            t4643 = (t4637 + t4642);
            t4644 = (t4632 + t4639);
            t4645 = (t4633 + t4641);
            t4646 = (t4634 + t4643);
            t4647 = (t4644 - t4629);
            t4648 = (t4645 - t4630);
            t4649 = (t4646 - t4631);
            point(v, [t4647, t4648, t4649], 0.4000000059604645_f32, 1.0_f32);
        }
    }
}
fn kind_19(v: &mut ObjectRecord, other: &mut ObjectRecord, scratch: &mut V3) {
    let mut t4654: f32 = 0.0;
    let mut t4655: f32 = 0.0;
    let mut t4656: f32 = 0.0;
    let mut t4657: f32 = 0.0;
    let mut t4658: f32 = 0.0;
    let mut t4659: f32 = 0.0;
    let mut t4660: f32 = 0.0;
    let mut t4661: f32 = 0.0;
    let mut t4662: f32 = 0.0;
    let mut t4663: bool = false;
    let mut t4664: f32 = 0.0;
    let mut t4665: f32 = 0.0;
    let mut t4666: f32 = 0.0;
    let mut t4667: f32 = 0.0;
    let mut t4668: bool = false;
    let mut t4672: f32 = 0.0;
    let mut t4673: f32 = 0.0;
    let mut t4674: f32 = 0.0;
    let mut t4675: f32 = 0.0;
    let mut t4676: f32 = 0.0;
    let mut t4677: f32 = 0.0;
    let mut t4678: f32 = 0.0;
    let mut t4679: f32 = 0.0;
    let mut t4680: f32 = 0.0;
    let mut t4682: f32 = 0.0;
    let mut t4683: f32 = 0.0;
    let mut t4684: f32 = 0.0;
    let mut t4685: f32 = 0.0;
    let mut t4686: f32 = 0.0;
    let mut t4687: f32 = 0.0;
    let mut t4688: f32 = 0.0;
    let mut t4689: f32 = 0.0;
    let mut t4690: f32 = 0.0;
    let mut t4669: f32 = 0.0;
    let mut t4670: f32 = 0.0;
    let mut t4671: f32 = 0.0;
    t4654 = (v.vec(4)[0] - other.vec(4)[0]);
    t4655 = (v.vec(4)[1] - other.vec(4)[1]);
    t4656 = (v.vec(4)[2] - other.vec(4)[2]);
    t4657 = v.get(48);
    t4658 = (t4657 + 5.0_f32);
    t4659 = (t4654 * t4654);
    t4660 = (t4656 * t4656);
    t4661 = (t4658 * t4658);
    t4662 = (t4659 + t4660);
    t4663 = !(t4661 > t4662);
    if t4663 {
    } else {
        t4664 = (t4654 * 0.0_f32);
        t4665 = (t4656 * 0.0_f32);
        t4666 = (t4664 + t4655);
        t4667 = (t4666 + t4665);
        t4668 = !(17.0_f32 > t4667);
        if t4668 {
        } else {
            t4669 = other.get(4);
            t4670 = other.get(8);
            t4671 = other.get(12);
            line(
                v,
                [t4669, t4670, t4671],
                [0.0_f32, 1.0_f32, 0.0_f32],
                0.30000001192092896_f32,
            );
        }
        t4672 = (0.0_f32 * 15.0_f32);
        t4673 = (1.0_f32 * 15.0_f32);
        t4674 = (0.0_f32 * 15.0_f32);
        t4675 = other.get(4);
        t4676 = (t4672 + t4675);
        t4677 = other.get(8);
        t4678 = (t4673 + t4677);
        t4679 = other.get(12);
        t4680 = (t4674 + t4679);
        point(v, [t4676, t4678, t4680], 4.0_f32, 1.0_f32);
        t4682 = (0.0_f32 * 6.0_f32);
        t4683 = (1.0_f32 * 6.0_f32);
        t4684 = (0.0_f32 * 6.0_f32);
        t4685 = other.get(4);
        t4686 = (t4682 + t4685);
        t4687 = other.get(8);
        t4688 = (t4683 + t4687);
        t4689 = other.get(12);
        t4690 = (t4684 + t4689);
        point(v, [t4686, t4688, t4690], 5.0_f32, 1.0_f32);
    }
}
fn kind_20(v: &mut ObjectRecord, other: &mut ObjectRecord, scratch: &mut V3) {
    let mut t4695: f32 = 0.0;
    let mut t4696: f32 = 0.0;
    let mut t4697: f32 = 0.0;
    let mut t4698: f32 = 0.0;
    let mut t4699: f32 = 0.0;
    let mut t4700: f32 = 0.0;
    let mut t4701: f32 = 0.0;
    let mut t4702: f32 = 0.0;
    let mut t4703: f32 = 0.0;
    let mut t4704: bool = false;
    let mut t4705: f32 = 0.0;
    let mut t4706: f32 = 0.0;
    let mut t4707: f32 = 0.0;
    let mut t4708: f32 = 0.0;
    let mut t4709: bool = false;
    let mut t4713: f32 = 0.0;
    let mut t4714: f32 = 0.0;
    let mut t4715: f32 = 0.0;
    let mut t4716: f32 = 0.0;
    let mut t4717: f32 = 0.0;
    let mut t4718: f32 = 0.0;
    let mut t4719: f32 = 0.0;
    let mut t4720: f32 = 0.0;
    let mut t4721: f32 = 0.0;
    let mut t4710: f32 = 0.0;
    let mut t4711: f32 = 0.0;
    let mut t4712: f32 = 0.0;
    t4695 = (v.vec(4)[0] - other.vec(4)[0]);
    t4696 = (v.vec(4)[1] - other.vec(4)[1]);
    t4697 = (v.vec(4)[2] - other.vec(4)[2]);
    t4698 = v.get(48);
    t4699 = (t4698 + 5.0_f32);
    t4700 = (t4695 * t4695);
    t4701 = (t4697 * t4697);
    t4702 = (t4699 * t4699);
    t4703 = (t4700 + t4701);
    t4704 = !(t4702 > t4703);
    if t4704 {
    } else {
        t4705 = (t4695 * 0.0_f32);
        t4706 = (t4697 * 0.0_f32);
        t4707 = (t4705 + t4696);
        t4708 = (t4707 + t4706);
        t4709 = !(15.0_f32 > t4708);
        if t4709 {
        } else {
            t4710 = other.get(4);
            t4711 = other.get(8);
            t4712 = other.get(12);
            line(
                v,
                [t4710, t4711, t4712],
                [0.0_f32, 1.0_f32, 0.0_f32],
                0.30000001192092896_f32,
            );
        }
        t4713 = (0.0_f32 * 12.0_f32);
        t4714 = (1.0_f32 * 12.0_f32);
        t4715 = (0.0_f32 * 12.0_f32);
        t4716 = other.get(4);
        t4717 = (t4713 + t4716);
        t4718 = other.get(8);
        t4719 = (t4714 + t4718);
        t4720 = other.get(12);
        t4721 = (t4715 + t4720);
        point(v, [t4717, t4719, t4721], 5.0_f32, 1.0_f32);
    }
}
fn kind_21(v: &mut ObjectRecord, other: &mut ObjectRecord, scratch: &mut V3) {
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
    let mut t4735: bool = false;
    let mut t4736: f32 = 0.0;
    let mut t4737: f32 = 0.0;
    let mut t4738: f32 = 0.0;
    let mut t4739: f32 = 0.0;
    let mut t4740: bool = false;
    let mut t4741: f32 = 0.0;
    let mut t4742: f32 = 0.0;
    let mut t4743: f32 = 0.0;
    let mut t4744: bool = false;
    let mut t4764: bool = false;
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
    let mut t4800: f32 = 0.0;
    let mut t4801: f32 = 0.0;
    let mut t4802: f32 = 0.0;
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
    let mut t4745: bool = false;
    let mut t4765: bool = false;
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
    t4723 = scratch[0];
    t4724 = scratch[1];
    t4725 = scratch[2];
    t4726 = (v.vec(4)[0] - other.vec(4)[0]);
    t4727 = (v.vec(4)[1] - other.vec(4)[1]);
    t4728 = (v.vec(4)[2] - other.vec(4)[2]);
    t4729 = v.get(48);
    t4730 = (t4729 + 1.7000000476837158_f32);
    t4731 = (t4726 * t4726);
    t4732 = (t4728 * t4728);
    t4733 = (t4730 * t4730);
    t4734 = (t4731 + t4732);
    t4735 = !(t4733 > t4734);
    if t4735 {
    } else {
        t4736 = (t4726 * 0.0_f32);
        t4737 = (t4728 * 0.0_f32);
        t4738 = (t4736 + t4727);
        t4739 = (t4738 + t4737);
        t4740 = !(7.0_f32 > t4739);
        if t4740 {
        } else {
            t4741 = other.get(4);
            t4742 = other.get(8);
            t4743 = other.get(12);
            line(
                v,
                [t4741, t4742, t4743],
                [0.0_f32, 1.0_f32, 0.0_f32],
                0.30000001192092896_f32,
            );
            t4744 = !(t4739 > 3.5_f32);
            if t4744 {
            } else {
                t4745 = !(5.5_f32 > t4739);
                if t4745 {
                } else {
                    t4746 = other.get(16);
                    t4747 = (t4746 * 1.399999976158142_f32);
                    t4748 = other.get(20);
                    t4749 = (t4748 * 1.399999976158142_f32);
                    t4750 = other.get(24);
                    t4751 = (t4750 * 1.399999976158142_f32);
                    t4752 = other.get(4);
                    t4753 = (t4747 + t4752);
                    t4754 = other.get(8);
                    t4755 = (t4749 + t4754);
                    t4756 = other.get(12);
                    t4757 = (t4751 + t4756);
                    line(
                        v,
                        [t4753, t4755, t4757],
                        [0.0_f32, 1.0_f32, 0.0_f32],
                        0.30000001192092896_f32,
                    );
                }
            }
            t4764 = !(t4739 > 2.5_f32);
            if t4764 {
            } else {
                t4765 = !(4.5_f32 > t4739);
                if t4765 {
                } else {
                    t4766 = other.get(16);
                    t4767 = (t4766 * 1.399999976158142_f32);
                    t4768 = other.get(20);
                    t4769 = (t4768 * 1.399999976158142_f32);
                    t4770 = other.get(24);
                    t4771 = (t4770 * 1.399999976158142_f32);
                    t4772 = other.get(4);
                    t4773 = (t4767 + t4772);
                    t4774 = other.get(8);
                    t4775 = (t4769 + t4774);
                    t4776 = other.get(12);
                    t4777 = (t4771 + t4776);
                    line(
                        v,
                        [t4773, t4775, t4777],
                        [0.0_f32, 1.0_f32, 0.0_f32],
                        0.30000001192092896_f32,
                    );
                }
            }
            t4784 = (t4723 * 1.399999976158142_f32);
            t4785 = (t4724 * 1.399999976158142_f32);
            t4786 = (t4725 * 1.399999976158142_f32);
            t4787 = (0.0_f32 * 3.5_f32);
            t4788 = (1.0_f32 * 3.5_f32);
            t4789 = (0.0_f32 * 3.5_f32);
            t4790 = other.get(4);
            t4791 = (t4787 + t4790);
            t4792 = other.get(8);
            t4793 = (t4788 + t4792);
            t4794 = other.get(12);
            t4795 = (t4789 + t4794);
            t4796 = (t4784 + t4791);
            t4797 = (t4785 + t4793);
            t4798 = (t4786 + t4795);
            point(v, [t4796, t4797, t4798], 0.30000001192092896_f32, 1.5_f32);
            t4800 = (t4723 * 1.399999976158142_f32);
            t4801 = (t4724 * 1.399999976158142_f32);
            t4802 = (t4725 * 1.399999976158142_f32);
            t4803 = (0.0_f32 * 2.5_f32);
            t4804 = (1.0_f32 * 2.5_f32);
            t4805 = (0.0_f32 * 2.5_f32);
            t4806 = other.get(4);
            t4807 = (t4803 + t4806);
            t4808 = other.get(8);
            t4809 = (t4804 + t4808);
            t4810 = other.get(12);
            t4811 = (t4805 + t4810);
            t4812 = (t4807 - t4800);
            t4813 = (t4809 - t4801);
            t4814 = (t4811 - t4802);
            point(v, [t4812, t4813, t4814], 0.30000001192092896_f32, 1.5_f32);
        }
    }
}
fn kind_22(v: &mut ObjectRecord, other: &mut ObjectRecord, scratch: &mut V3) {
    let mut t4819: f32 = 0.0;
    let mut t4820: f32 = 0.0;
    let mut t4821: f32 = 0.0;
    let mut t4822: f32 = 0.0;
    let mut t4823: f32 = 0.0;
    let mut t4824: f32 = 0.0;
    let mut t4825: f32 = 0.0;
    let mut t4826: f32 = 0.0;
    let mut t4827: f32 = 0.0;
    let mut t4828: bool = false;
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
    let mut t4858: f32 = 0.0;
    let mut t4859: f32 = 0.0;
    let mut t4860: f32 = 0.0;
    let mut t4861: f32 = 0.0;
    let mut t4862: f32 = 0.0;
    let mut t4863: f32 = 0.0;
    let mut t4864: f32 = 0.0;
    let mut t4865: f32 = 0.0;
    let mut t4866: f32 = 0.0;
    let mut t4867: bool = false;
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
    let mut t4902: f32 = 0.0;
    let mut t4903: f32 = 0.0;
    let mut t4904: f32 = 0.0;
    let mut t4905: f32 = 0.0;
    let mut t4906: f32 = 0.0;
    let mut t4907: f32 = 0.0;
    let mut t4908: f32 = 0.0;
    let mut t4909: f32 = 0.0;
    let mut t4911: f32 = 0.0;
    let mut t4912: f32 = 0.0;
    let mut t4913: f32 = 0.0;
    let mut t4914: f32 = 0.0;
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
    let mut t4930: bool = false;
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
    let mut t4931: bool = false;
    let mut t4932: bool = false;
    let mut t4949: f32 = 0.0;
    let mut t4950: f32 = 0.0;
    let mut t4951: f32 = 0.0;
    let mut t4952: f32 = 0.0;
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
    let mut t4933: bool = false;
    let mut t4934: f32 = 0.0;
    let mut t4935: f32 = 0.0;
    let mut t4936: f32 = 0.0;
    t4819 = (v.vec(4)[0] - other.vec(4)[0]);
    t4820 = (v.vec(4)[1] - other.vec(4)[1]);
    t4821 = (v.vec(4)[2] - other.vec(4)[2]);
    t4822 = v.get(48);
    t4823 = (t4822 + 9.399999618530273_f32);
    t4824 = (t4819 * t4819);
    t4825 = (t4821 * t4821);
    t4826 = (t4823 * t4823);
    t4827 = (t4824 + t4825);
    t4828 = !(t4826 > t4827);
    if t4828 {
    } else {
        t4829 = other.get(16);
        t4830 = other.get(20);
        scratch[0] = t4829;
        scratch[1] = t4830;
        t4831 = other.get(24);
        scratch[2] = t4831;
        t4832 = (t4830 * 0.0_f32);
        t4833 = (t4829 * 0.0_f32);
        t4834 = (t4831 * 0.0_f32);
        t4835 = (t4831 - t4832);
        t4836 = (t4832 - t4829);
        t4837 = (t4833 - t4834);
        t4838 = (t4835 * t4835);
        t4839 = (t4837 * t4837);
        t4840 = (t4839 + t4838);
        t4841 = (t4836 * t4836);
        t4842 = (t4840 + t4841);
        t4843 = sqrt(t4842);
        t4844 = (t4843 + 0.0010000000474974513_f32);
        t4845 = (t4835 / t4844);
        t4846 = (t4837 / t4844);
        t4847 = (t4836 / t4844);
        t4848 = (t4845 * t4830);
        t4849 = (t4846 * t4829);
        t4850 = (t4845 * t4831);
        t4851 = (t4849 - t4848);
        t4852 = (t4846 * t4831);
        t4853 = (t4847 * t4830);
        t4854 = (t4847 * t4829);
        t4855 = (t4853 - t4852);
        t4856 = (t4850 - t4854);
        t4857 = (t4820 * t4856);
        t4858 = (t4819 * t4855);
        t4859 = (t4820 * t4830);
        t4860 = (t4819 * t4829);
        t4861 = (t4857 + t4858);
        t4862 = (t4860 + t4859);
        t4863 = (t4821 * t4851);
        t4864 = (t4821 * t4831);
        t4865 = (t4861 + t4863);
        t4866 = (t4862 + t4864);
        t4867 = !(12.0_f32 > t4865);
        if t4867 {
        } else {
            t4868 = other.get(16);
            t4869 = (t4868 * 9.0_f32);
            t4870 = other.get(20);
            t4871 = (t4870 * 9.0_f32);
            t4872 = other.get(24);
            t4873 = (t4872 * 9.0_f32);
            t4874 = other.get(4);
            t4875 = (t4874 - t4869);
            t4876 = other.get(8);
            t4877 = (t4876 - t4871);
            t4878 = other.get(12);
            t4879 = (t4878 - t4873);
            line(
                v,
                [t4875, t4877, t4879],
                [t4855, t4856, t4851],
                0.4000000059604645_f32,
            );
            t4880 = other.get(16);
            t4881 = (t4880 * 9.0_f32);
            t4882 = other.get(20);
            t4883 = (t4882 * 9.0_f32);
            t4884 = other.get(24);
            t4885 = (t4884 * 9.0_f32);
            t4886 = other.get(4);
            t4887 = (t4881 + t4886);
            t4888 = other.get(8);
            t4889 = (t4883 + t4888);
            t4890 = other.get(12);
            t4891 = (t4885 + t4890);
            line(
                v,
                [t4887, t4889, t4891],
                [t4855, t4856, t4851],
                0.4000000059604645_f32,
            );
        }
        t4892 = (t4855 * 12.0_f32);
        t4893 = (t4856 * 12.0_f32);
        t4894 = (t4851 * 12.0_f32);
        t4895 = other.get(16);
        t4896 = (t4895 * 9.0_f32);
        t4897 = other.get(20);
        t4898 = (t4897 * 9.0_f32);
        t4899 = other.get(24);
        t4900 = (t4899 * 9.0_f32);
        t4901 = other.get(4);
        t4902 = (t4896 + t4901);
        t4903 = other.get(8);
        t4904 = (t4898 + t4903);
        t4905 = other.get(12);
        t4906 = (t4900 + t4905);
        t4907 = (t4892 + t4902);
        t4908 = (t4893 + t4904);
        t4909 = (t4894 + t4906);
        point(v, [t4907, t4908, t4909], 0.4000000059604645_f32, 1.0_f32);
        t4911 = (t4855 * 12.0_f32);
        t4912 = (t4856 * 12.0_f32);
        t4913 = (t4851 * 12.0_f32);
        t4914 = other.get(16);
        t4915 = (t4914 * 9.0_f32);
        t4916 = other.get(20);
        t4917 = (t4916 * 9.0_f32);
        t4918 = other.get(24);
        t4919 = (t4918 * 9.0_f32);
        t4920 = other.get(4);
        t4921 = (t4920 - t4915);
        t4922 = other.get(8);
        t4923 = (t4922 - t4917);
        t4924 = other.get(12);
        t4925 = (t4924 - t4919);
        t4926 = (t4911 + t4921);
        t4927 = (t4912 + t4923);
        t4928 = (t4913 + t4925);
        point(v, [t4926, t4927, t4928], 0.4000000059604645_f32, 1.0_f32);
        t4930 = !(9.0_f32 > t4866);
        if t4930 {
        } else {
            t4931 = !(t4866 > -9.0_f32);
            if t4931 {
            } else {
                t4932 = !(11.699999809265137_f32 > t4865);
                if t4932 {
                } else {
                    t4933 = !(t4865 > 8.300000190734863_f32);
                    if t4933 {
                    } else {
                        t4934 = other.get(4);
                        t4935 = other.get(8);
                        t4936 = other.get(12);
                        plane(
                            v,
                            [t4934, t4935, t4936],
                            [t4845, t4846, t4847],
                            0.20000000298023224_f32,
                        );
                    }
                }
                t4949 = (t4855 * 11.699999809265137_f32);
                t4950 = (t4856 * 11.699999809265137_f32);
                t4951 = (t4851 * 11.699999809265137_f32);
                t4952 = other.get(4);
                t4953 = (t4949 + t4952);
                t4954 = other.get(8);
                t4955 = (t4950 + t4954);
                t4956 = other.get(12);
                t4957 = (t4951 + t4956);
                line(
                    v,
                    [t4953, t4955, t4957],
                    [t4829, t4830, t4831],
                    0.20000000298023224_f32,
                );
                t4958 = (t4855 * 8.300000190734863_f32);
                t4959 = (t4856 * 8.300000190734863_f32);
                t4960 = (t4851 * 8.300000190734863_f32);
                t4961 = other.get(4);
                t4962 = (t4958 + t4961);
                t4963 = other.get(8);
                t4964 = (t4959 + t4963);
                t4965 = other.get(12);
                t4966 = (t4960 + t4965);
                line(
                    v,
                    [t4962, t4964, t4966],
                    [t4829, t4830, t4831],
                    0.20000000298023224_f32,
                );
            }
        }
    }
}
fn kind_23(v: &mut ObjectRecord, other: &mut ObjectRecord, scratch: &mut V3) {
    let mut t4970: f32 = 0.0;
    let mut t4971: f32 = 0.0;
    let mut t4972: f32 = 0.0;
    let mut t4973: f32 = 0.0;
    let mut t4974: f32 = 0.0;
    let mut t4975: f32 = 0.0;
    let mut t4976: f32 = 0.0;
    let mut t4977: f32 = 0.0;
    let mut t4978: f32 = 0.0;
    let mut t4979: bool = false;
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
    let mut t5006: f32 = 0.0;
    let mut t5007: f32 = 0.0;
    let mut t5008: f32 = 0.0;
    let mut t5009: f32 = 0.0;
    let mut t5010: f32 = 0.0;
    let mut t5011: f32 = 0.0;
    let mut t5012: f32 = 0.0;
    let mut t5013: f32 = 0.0;
    let mut t5014: f32 = 0.0;
    let mut t5015: f32 = 0.0;
    let mut t5016: f32 = 0.0;
    let mut t5017: f32 = 0.0;
    let mut t5018: bool = false;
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
    let mut t5055: f32 = 0.0;
    let mut t5056: f32 = 0.0;
    let mut t5057: f32 = 0.0;
    let mut t5058: f32 = 0.0;
    let mut t5059: f32 = 0.0;
    let mut t5060: f32 = 0.0;
    let mut t5061: f32 = 0.0;
    let mut t5062: f32 = 0.0;
    let mut t5063: f32 = 0.0;
    let mut t5064: f32 = 0.0;
    let mut t5065: f32 = 0.0;
    let mut t5067: f32 = 0.0;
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
    let mut t5019: bool = false;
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
    let mut t5020: bool = false;
    let mut t5021: f32 = 0.0;
    let mut t5022: f32 = 0.0;
    let mut t5023: f32 = 0.0;
    t4970 = (v.vec(4)[0] - other.vec(4)[0]);
    t4971 = (v.vec(4)[1] - other.vec(4)[1]);
    t4972 = (v.vec(4)[2] - other.vec(4)[2]);
    t4973 = v.get(48);
    t4974 = (t4973 + 3.0_f32);
    t4975 = (t4970 * t4970);
    t4976 = (t4972 * t4972);
    t4977 = (t4974 * t4974);
    t4978 = (t4975 + t4976);
    t4979 = !(t4977 > t4978);
    if t4979 {
    } else {
        t4980 = other.get(16);
        t4981 = other.get(20);
        t4982 = other.get(24);
        scratch[0] = t4980;
        scratch[1] = t4981;
        scratch[2] = t4982;
        t4983 = (t4981 * 0.0_f32);
        t4984 = (t4980 * 0.0_f32);
        t4985 = (t4982 * 0.0_f32);
        t4986 = (t4982 - t4983);
        t4987 = (t4983 - t4980);
        t4988 = (t4984 - t4985);
        t4989 = (t4986 * t4986);
        t4990 = (t4988 * t4988);
        t4991 = (t4990 + t4989);
        t4992 = (t4987 * t4987);
        t4993 = (t4991 + t4992);
        t4994 = sqrt(t4993);
        t4995 = (t4994 + 0.0010000000474974513_f32);
        t4996 = (t4986 / t4995);
        t4997 = (t4988 / t4995);
        t4998 = (t4987 / t4995);
        t4999 = (t4996 * t4981);
        t5000 = (t4997 * t4980);
        t5001 = (t4996 * t4982);
        t5002 = (t5000 - t4999);
        t5003 = (t4997 * t4982);
        t5004 = (t4998 * t4981);
        t5005 = (t4998 * t4980);
        t5006 = (t5004 - t5003);
        t5007 = (t5001 - t5005);
        t5008 = (t4971 * t5007);
        t5009 = (t4970 * t5006);
        t5010 = (t4971 * t4981);
        t5011 = (t4970 * t4980);
        t5012 = (t5008 + t5009);
        t5013 = (t5011 + t5010);
        t5014 = (t4972 * t5002);
        t5015 = (t4972 * t4982);
        t5016 = (t5012 + t5014);
        t5017 = (t5013 + t5015);
        t5018 = !(2.0_f32 > t5016);
        if t5018 {
        } else {
            t5019 = !(t5017 > -2.799999952316284_f32);
            if t5019 {
            } else {
                t5020 = !(2.799999952316284_f32 > t5017);
                if t5020 {
                } else {
                    t5021 = other.get(4);
                    t5022 = other.get(8);
                    t5023 = other.get(12);
                    plane(
                        v,
                        [t5021, t5022, t5023],
                        [t4996, t4997, t4998],
                        0.20000000298023224_f32,
                    );
                }
            }
            t5024 = (t4980 * 2.799999952316284_f32);
            t5025 = (t4981 * 2.799999952316284_f32);
            t5026 = (t4982 * 2.799999952316284_f32);
            t5027 = other.get(4);
            t5028 = (t5024 + t5027);
            t5029 = other.get(8);
            t5030 = (t5025 + t5029);
            t5031 = other.get(12);
            t5032 = (t5026 + t5031);
            line(
                v,
                [t5028, t5030, t5032],
                [t5006, t5007, t5002],
                0.20000000298023224_f32,
            );
            t5033 = (t4980 * 2.799999952316284_f32);
            t5034 = (t4981 * 2.799999952316284_f32);
            t5035 = (t4982 * 2.799999952316284_f32);
            t5036 = other.get(4);
            t5037 = (t5036 - t5033);
            t5038 = other.get(8);
            t5039 = (t5038 - t5034);
            t5040 = other.get(12);
            t5041 = (t5040 - t5035);
            line(
                v,
                [t5037, t5039, t5041],
                [t5006, t5007, t5002],
                0.20000000298023224_f32,
            );
        }
        t5042 = (t5006 * 2.0_f32);
        t5043 = (t5007 * 2.0_f32);
        t5044 = (t5002 * 2.0_f32);
        t5045 = other.get(4);
        t5046 = (t5042 + t5045);
        t5047 = other.get(8);
        t5048 = (t5043 + t5047);
        t5049 = other.get(12);
        t5050 = (t5044 + t5049);
        line(
            v,
            [t5046, t5048, t5050],
            [t4980, t4981, t4982],
            0.20000000298023224_f32,
        );
        t5051 = (t4980 * 2.799999952316284_f32);
        t5052 = (t4981 * 2.799999952316284_f32);
        t5053 = (t4982 * 2.799999952316284_f32);
        t5054 = (t5006 * 2.0_f32);
        t5055 = (t5007 * 2.0_f32);
        t5056 = (t5002 * 2.0_f32);
        t5057 = other.get(4);
        t5058 = (t5054 + t5057);
        t5059 = other.get(8);
        t5060 = (t5055 + t5059);
        t5061 = other.get(12);
        t5062 = (t5056 + t5061);
        t5063 = (t5051 + t5058);
        t5064 = (t5052 + t5060);
        t5065 = (t5053 + t5062);
        point(v, [t5063, t5064, t5065], 0.20000000298023224_f32, 1.5_f32);
        t5067 = (t4980 * 2.799999952316284_f32);
        t5068 = (t4981 * 2.799999952316284_f32);
        t5069 = (t4982 * 2.799999952316284_f32);
        t5070 = (t5006 * 2.0_f32);
        t5071 = (t5007 * 2.0_f32);
        t5072 = (t5002 * 2.0_f32);
        t5073 = other.get(4);
        t5074 = (t5070 + t5073);
        t5075 = other.get(8);
        t5076 = (t5071 + t5075);
        t5077 = other.get(12);
        t5078 = (t5072 + t5077);
        t5079 = (t5074 - t5067);
        t5080 = (t5076 - t5068);
        t5081 = (t5078 - t5069);
        point(v, [t5079, t5080, t5081], 0.20000000298023224_f32, 1.5_f32);
    }
}
fn kind_24(v: &mut ObjectRecord, other: &mut ObjectRecord, scratch: &mut V3) {
    let mut t5086: f32 = 0.0;
    let mut t5087: f32 = 0.0;
    let mut t5088: f32 = 0.0;
    let mut t5089: f32 = 0.0;
    let mut t5090: f32 = 0.0;
    let mut t5091: f32 = 0.0;
    let mut t5092: f32 = 0.0;
    let mut t5093: f32 = 0.0;
    let mut t5094: f32 = 0.0;
    let mut t5095: bool = false;
    let mut t5096: f32 = 0.0;
    let mut t5097: f32 = 0.0;
    let mut t5098: f32 = 0.0;
    let mut t5099: f32 = 0.0;
    let mut t5100: bool = false;
    let mut t5104: f32 = 0.0;
    let mut t5105: f32 = 0.0;
    let mut t5106: f32 = 0.0;
    let mut t5107: f32 = 0.0;
    let mut t5108: f32 = 0.0;
    let mut t5109: f32 = 0.0;
    let mut t5110: f32 = 0.0;
    let mut t5111: f32 = 0.0;
    let mut t5112: f32 = 0.0;
    let mut t5101: f32 = 0.0;
    let mut t5102: f32 = 0.0;
    let mut t5103: f32 = 0.0;
    t5086 = (v.vec(4)[0] - other.vec(4)[0]);
    t5087 = (v.vec(4)[1] - other.vec(4)[1]);
    t5088 = (v.vec(4)[2] - other.vec(4)[2]);
    t5089 = v.get(48);
    t5090 = (t5089 + 0.699999988079071_f32);
    t5091 = (t5086 * t5086);
    t5092 = (t5088 * t5088);
    t5093 = (t5090 * t5090);
    t5094 = (t5091 + t5092);
    t5095 = !(t5093 > t5094);
    if t5095 {
    } else {
        t5096 = (t5086 * 0.0_f32);
        t5097 = (t5088 * 0.0_f32);
        t5098 = (t5096 + t5087);
        t5099 = (t5098 + t5097);
        t5100 = !(1.7000000476837158_f32 > t5099);
        if t5100 {
        } else {
            t5101 = other.get(4);
            t5102 = other.get(8);
            t5103 = other.get(12);
            line(
                v,
                [t5101, t5102, t5103],
                [0.0_f32, 1.0_f32, 0.0_f32],
                0.699999988079071_f32,
            );
        }
        t5104 = (0.0_f32 * 1.7000000476837158_f32);
        t5105 = (1.0_f32 * 1.7000000476837158_f32);
        t5106 = (0.0_f32 * 1.7000000476837158_f32);
        t5107 = other.get(4);
        t5108 = (t5104 + t5107);
        t5109 = other.get(8);
        t5110 = (t5105 + t5109);
        t5111 = other.get(12);
        t5112 = (t5106 + t5111);
        point(v, [t5108, t5110, t5112], 0.699999988079071_f32, 1.5_f32);
    }
}
fn kind_25(v: &mut ObjectRecord, other: &mut ObjectRecord, scratch: &mut V3) {
    let mut t5117: f32 = 0.0;
    let mut t5118: f32 = 0.0;
    let mut t5119: f32 = 0.0;
    let mut t5120: f32 = 0.0;
    let mut t5121: f32 = 0.0;
    let mut t5122: f32 = 0.0;
    let mut t5123: f32 = 0.0;
    let mut t5124: f32 = 0.0;
    let mut t5125: f32 = 0.0;
    let mut t5126: bool = false;
    let mut t5127: f32 = 0.0;
    let mut t5128: f32 = 0.0;
    let mut t5129: f32 = 0.0;
    let mut t5130: f32 = 0.0;
    let mut t5131: bool = false;
    let mut t5132: f32 = 0.0;
    let mut t5133: f32 = 0.0;
    let mut t5134: f32 = 0.0;
    t5117 = (v.vec(4)[0] - other.vec(4)[0]);
    t5118 = (v.vec(4)[1] - other.vec(4)[1]);
    t5119 = (v.vec(4)[2] - other.vec(4)[2]);
    t5120 = v.get(48);
    t5121 = (t5120 + 2.799999952316284_f32);
    t5122 = (t5117 * t5117);
    t5123 = (t5119 * t5119);
    t5124 = (t5121 * t5121);
    t5125 = (t5122 + t5123);
    t5126 = !(t5124 > t5125);
    if t5126 {
    } else {
        t5127 = (t5117 * 0.0_f32);
        t5128 = (t5119 * 0.0_f32);
        t5129 = (t5127 + t5118);
        t5130 = (t5129 + t5128);
        t5131 = !(1.7000000476837158_f32 > t5130);
        if t5131 {
        } else {
            t5132 = other.get(4);
            t5133 = other.get(8);
            t5134 = other.get(12);
            line(
                v,
                [t5132, t5133, t5134],
                [0.0_f32, 1.0_f32, 0.0_f32],
                0.699999988079071_f32,
            );
        }
    }
}
fn kind_26(v: &mut ObjectRecord, other: &mut ObjectRecord, scratch: &mut V3) {
    let mut t5138: f32 = 0.0;
    let mut t5139: f32 = 0.0;
    let mut t5140: f32 = 0.0;
    let mut t5141: f32 = 0.0;
    let mut t5142: f32 = 0.0;
    let mut t5143: f32 = 0.0;
    let mut t5144: f32 = 0.0;
    let mut t5145: f32 = 0.0;
    let mut t5146: f32 = 0.0;
    let mut t5147: bool = false;
    let mut t5148: f32 = 0.0;
    let mut t5149: f32 = 0.0;
    let mut t5150: f32 = 0.0;
    let mut t5151: f32 = 0.0;
    let mut t5152: bool = false;
    let mut t5156: f32 = 0.0;
    let mut t5157: f32 = 0.0;
    let mut t5158: f32 = 0.0;
    let mut t5159: f32 = 0.0;
    let mut t5160: f32 = 0.0;
    let mut t5161: f32 = 0.0;
    let mut t5162: f32 = 0.0;
    let mut t5163: f32 = 0.0;
    let mut t5164: f32 = 0.0;
    let mut t5153: f32 = 0.0;
    let mut t5154: f32 = 0.0;
    let mut t5155: f32 = 0.0;
    t5138 = (v.vec(4)[0] - other.vec(4)[0]);
    t5139 = (v.vec(4)[1] - other.vec(4)[1]);
    t5140 = (v.vec(4)[2] - other.vec(4)[2]);
    t5141 = v.get(48);
    t5142 = (t5141 + 0.20000000298023224_f32);
    t5143 = (t5138 * t5138);
    t5144 = (t5140 * t5140);
    t5145 = (t5142 * t5142);
    t5146 = (t5143 + t5144);
    t5147 = !(t5145 > t5146);
    if t5147 {
    } else {
        t5148 = (t5138 * 0.0_f32);
        t5149 = (t5140 * 0.0_f32);
        t5150 = (t5148 + t5139);
        t5151 = (t5150 + t5149);
        t5152 = !(5.0_f32 > t5151);
        if t5152 {
        } else {
            t5153 = other.get(4);
            t5154 = other.get(8);
            t5155 = other.get(12);
            line(
                v,
                [t5153, t5154, t5155],
                [0.0_f32, 1.0_f32, 0.0_f32],
                0.20000000298023224_f32,
            );
        }
        t5156 = (0.0_f32 * 5.0_f32);
        t5157 = (1.0_f32 * 5.0_f32);
        t5158 = (0.0_f32 * 5.0_f32);
        t5159 = other.get(4);
        t5160 = (t5156 + t5159);
        t5161 = other.get(8);
        t5162 = (t5157 + t5161);
        t5163 = other.get(12);
        t5164 = (t5158 + t5163);
        point(v, [t5160, t5162, t5164], 0.20000000298023224_f32, 1.5_f32);
    }
}
fn kind_27(v: &mut ObjectRecord, other: &mut ObjectRecord, scratch: &mut V3) {
    let mut t5169: f32 = 0.0;
    let mut t5170: f32 = 0.0;
    let mut t5171: f32 = 0.0;
    let mut t5172: f32 = 0.0;
    let mut t5173: f32 = 0.0;
    let mut t5174: f32 = 0.0;
    let mut t5175: f32 = 0.0;
    let mut t5176: f32 = 0.0;
    let mut t5177: f32 = 0.0;
    let mut t5178: bool = false;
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
    let mut t5210: f32 = 0.0;
    let mut t5211: f32 = 0.0;
    let mut t5212: f32 = 0.0;
    let mut t5213: f32 = 0.0;
    let mut t5214: f32 = 0.0;
    let mut t5215: f32 = 0.0;
    let mut t5216: f32 = 0.0;
    let mut t5217: bool = false;
    let mut t5222: bool = false;
    let mut t5227: f32 = 0.0;
    let mut t5228: f32 = 0.0;
    let mut t5229: f32 = 0.0;
    let mut t5230: f32 = 0.0;
    let mut t5231: f32 = 0.0;
    let mut t5232: f32 = 0.0;
    let mut t5233: f32 = 0.0;
    let mut t5234: f32 = 0.0;
    let mut t5235: f32 = 0.0;
    let mut t5236: f32 = 0.0;
    let mut t5237: f32 = 0.0;
    let mut t5238: f32 = 0.0;
    let mut t5239: f32 = 0.0;
    let mut t5240: f32 = 0.0;
    let mut t5241: f32 = 0.0;
    let mut t5242: f32 = 0.0;
    let mut t5243: f32 = 0.0;
    let mut t5244: f32 = 0.0;
    let mut t5245: f32 = 0.0;
    let mut t5246: f32 = 0.0;
    let mut t5247: f32 = 0.0;
    let mut t5248: f32 = 0.0;
    let mut t5249: f32 = 0.0;
    let mut t5250: f32 = 0.0;
    let mut t5251: f32 = 0.0;
    let mut t5252: f32 = 0.0;
    let mut t5253: f32 = 0.0;
    let mut t5254: f32 = 0.0;
    let mut t5255: f32 = 0.0;
    let mut t5256: f32 = 0.0;
    let mut t5257: f32 = 0.0;
    let mut t5258: f32 = 0.0;
    let mut t5259: f32 = 0.0;
    let mut t5260: f32 = 0.0;
    let mut t5261: f32 = 0.0;
    let mut t5262: f32 = 0.0;
    let mut t5263: f32 = 0.0;
    let mut t5264: f32 = 0.0;
    let mut t5265: f32 = 0.0;
    let mut t5266: f32 = 0.0;
    let mut t5267: f32 = 0.0;
    let mut t5268: f32 = 0.0;
    let mut t5269: f32 = 0.0;
    let mut t5270: f32 = 0.0;
    let mut t5271: f32 = 0.0;
    let mut t5272: f32 = 0.0;
    let mut t5273: f32 = 0.0;
    let mut t5274: f32 = 0.0;
    let mut t5275: f32 = 0.0;
    let mut t5276: f32 = 0.0;
    let mut t5277: f32 = 0.0;
    let mut t5278: f32 = 0.0;
    let mut t5279: f32 = 0.0;
    let mut t5280: f32 = 0.0;
    let mut t5281: f32 = 0.0;
    let mut t5282: f32 = 0.0;
    let mut t5283: f32 = 0.0;
    let mut t5284: f32 = 0.0;
    let mut t5285: f32 = 0.0;
    let mut t5286: f32 = 0.0;
    let mut t5218: bool = false;
    let mut t5223: bool = false;
    let mut t5219: f32 = 0.0;
    let mut t5220: f32 = 0.0;
    let mut t5221: f32 = 0.0;
    let mut t5224: f32 = 0.0;
    let mut t5225: f32 = 0.0;
    let mut t5226: f32 = 0.0;
    t5169 = (v.vec(4)[0] - other.vec(4)[0]);
    t5170 = (v.vec(4)[1] - other.vec(4)[1]);
    t5171 = (v.vec(4)[2] - other.vec(4)[2]);
    t5172 = v.get(48);
    t5173 = (t5172 + 8.5_f32);
    t5174 = (t5169 * t5169);
    t5175 = (t5171 * t5171);
    t5176 = (t5173 * t5173);
    t5177 = (t5174 + t5175);
    t5178 = !(t5176 > t5177);
    if t5178 {
    } else {
        t5179 = other.get(16);
        t5180 = other.get(20);
        t5181 = other.get(24);
        scratch[0] = t5179;
        scratch[1] = t5180;
        scratch[2] = t5181;
        t5182 = (t5180 * 0.0_f32);
        t5183 = (t5181 * 0.0_f32);
        t5184 = (t5179 * 0.0_f32);
        t5185 = (t5181 - t5182);
        t5186 = (t5182 - t5179);
        t5187 = (t5184 - t5183);
        t5188 = (t5185 * t5185);
        t5189 = (t5187 * t5187);
        t5190 = (t5186 * t5186);
        t5191 = (t5188 + t5189);
        t5192 = (t5191 + t5190);
        t5193 = sqrt(t5192);
        t5194 = (t5193 + 0.0010000000474974513_f32);
        t5195 = (t5187 / t5194);
        t5196 = (t5185 / t5194);
        t5197 = (t5186 / t5194);
        t5198 = (t5195 * t5179);
        t5199 = (t5196 * t5180);
        t5200 = (t5196 * t5181);
        t5201 = (t5198 - t5199);
        t5202 = (t5197 * t5179);
        t5203 = (t5197 * t5180);
        t5204 = (t5200 - t5202);
        t5205 = (t5195 * t5181);
        t5206 = (t5203 - t5205);
        t5207 = (t5170 * t5195);
        t5208 = (t5169 * t5196);
        t5209 = (t5169 * t5179);
        t5210 = (t5207 + t5208);
        t5211 = (t5171 * t5197);
        t5212 = (t5170 * t5180);
        t5213 = (t5210 + t5211);
        t5214 = (t5209 + t5212);
        t5215 = (t5171 * t5181);
        t5216 = (t5214 + t5215);
        t5217 = !(t5213 > -6.0_f32);
        if t5217 {
        } else {
            t5218 = !(6.0_f32 > t5213);
            if t5218 {
            } else {
                t5219 = other.get(4);
                t5220 = other.get(8);
                t5221 = other.get(12);
                plane(v, [t5219, t5220, t5221], [t5179, t5180, t5181], 6.0_f32);
            }
        }
        t5222 = !(t5216 > -6.0_f32);
        if t5222 {
        } else {
            t5223 = !(6.0_f32 > t5216);
            if t5223 {
            } else {
                t5224 = other.get(4);
                t5225 = other.get(8);
                t5226 = other.get(12);
                plane(v, [t5224, t5225, t5226], [t5196, t5195, t5197], 6.0_f32);
            }
        }
        t5227 = (t5179 * 6.0_f32);
        t5228 = (t5180 * 6.0_f32);
        t5229 = (t5181 * 6.0_f32);
        t5230 = (t5196 * 6.0_f32);
        t5231 = (t5195 * 6.0_f32);
        t5232 = (t5197 * 6.0_f32);
        t5233 = other.get(4);
        t5234 = (t5230 + t5233);
        t5235 = other.get(8);
        t5236 = (t5231 + t5235);
        t5237 = other.get(12);
        t5238 = (t5232 + t5237);
        t5239 = (t5227 + t5234);
        t5240 = (t5228 + t5236);
        t5241 = (t5229 + t5238);
        line(v, [t5239, t5240, t5241], [t5206, t5204, t5201], 0.0_f32);
        t5242 = (t5179 * 6.0_f32);
        t5243 = (t5180 * 6.0_f32);
        t5244 = (t5181 * 6.0_f32);
        t5245 = (t5196 * 6.0_f32);
        t5246 = (t5195 * 6.0_f32);
        t5247 = (t5197 * 6.0_f32);
        t5248 = other.get(4);
        t5249 = (t5248 - t5245);
        t5250 = other.get(8);
        t5251 = (t5250 - t5246);
        t5252 = other.get(12);
        t5253 = (t5252 - t5247);
        t5254 = (t5242 + t5249);
        t5255 = (t5243 + t5251);
        t5256 = (t5244 + t5253);
        line(v, [t5254, t5255, t5256], [t5206, t5204, t5201], 0.0_f32);
        t5257 = (t5179 * 6.0_f32);
        t5258 = (t5180 * 6.0_f32);
        t5259 = (t5181 * 6.0_f32);
        t5260 = (t5196 * 6.0_f32);
        t5261 = (t5195 * 6.0_f32);
        t5262 = (t5197 * 6.0_f32);
        t5263 = other.get(4);
        t5264 = (t5260 + t5263);
        t5265 = other.get(8);
        t5266 = (t5261 + t5265);
        t5267 = other.get(12);
        t5268 = (t5262 + t5267);
        t5269 = (t5264 - t5257);
        t5270 = (t5266 - t5258);
        t5271 = (t5268 - t5259);
        line(v, [t5269, t5270, t5271], [t5206, t5204, t5201], 0.0_f32);
        t5272 = (t5179 * 6.0_f32);
        t5273 = (t5180 * 6.0_f32);
        t5274 = (t5181 * 6.0_f32);
        t5275 = (t5196 * 6.0_f32);
        t5276 = (t5195 * 6.0_f32);
        t5277 = (t5197 * 6.0_f32);
        t5278 = other.get(4);
        t5279 = (t5278 - t5275);
        t5280 = other.get(8);
        t5281 = (t5280 - t5276);
        t5282 = other.get(12);
        t5283 = (t5282 - t5277);
        t5284 = (t5279 - t5272);
        t5285 = (t5281 - t5273);
        t5286 = (t5283 - t5274);
        line(v, [t5284, t5285, t5286], [t5206, t5204, t5201], 0.0_f32);
    }
}
fn kind_28(v: &mut ObjectRecord, other: &mut ObjectRecord, scratch: &mut V3) {
    let mut t5290: f32 = 0.0;
    let mut t5291: f32 = 0.0;
    let mut t5292: f32 = 0.0;
    let mut t5293: f32 = 0.0;
    let mut t5294: f32 = 0.0;
    let mut t5295: f32 = 0.0;
    let mut t5296: f32 = 0.0;
    let mut t5297: f32 = 0.0;
    let mut t5298: f32 = 0.0;
    let mut t5299: bool = false;
    let mut t5300: f32 = 0.0;
    let mut t5301: f32 = 0.0;
    let mut t5302: f32 = 0.0;
    let mut t5303: f32 = 0.0;
    let mut t5304: f32 = 0.0;
    let mut t5305: f32 = 0.0;
    let mut t5306: f32 = 0.0;
    let mut t5307: f32 = 0.0;
    let mut t5308: f32 = 0.0;
    let mut t5309: f32 = 0.0;
    let mut t5310: f32 = 0.0;
    let mut t5311: f32 = 0.0;
    let mut t5312: f32 = 0.0;
    let mut t5313: f32 = 0.0;
    let mut t5314: f32 = 0.0;
    let mut t5315: f32 = 0.0;
    let mut t5316: f32 = 0.0;
    let mut t5317: f32 = 0.0;
    let mut t5318: f32 = 0.0;
    let mut t5319: f32 = 0.0;
    let mut t5320: f32 = 0.0;
    let mut t5321: f32 = 0.0;
    let mut t5322: f32 = 0.0;
    let mut t5323: f32 = 0.0;
    let mut t5324: f32 = 0.0;
    let mut t5325: f32 = 0.0;
    let mut t5326: f32 = 0.0;
    let mut t5327: f32 = 0.0;
    let mut t5328: f32 = 0.0;
    let mut t5329: f32 = 0.0;
    let mut t5330: f32 = 0.0;
    let mut t5331: f32 = 0.0;
    let mut t5332: f32 = 0.0;
    let mut t5333: f32 = 0.0;
    let mut t5334: f32 = 0.0;
    let mut t5335: f32 = 0.0;
    let mut t5336: f32 = 0.0;
    let mut t5337: f32 = 0.0;
    let mut t5338: bool = false;
    let mut t5343: bool = false;
    let mut t5348: f32 = 0.0;
    let mut t5349: f32 = 0.0;
    let mut t5350: f32 = 0.0;
    let mut t5351: f32 = 0.0;
    let mut t5352: f32 = 0.0;
    let mut t5353: f32 = 0.0;
    let mut t5354: f32 = 0.0;
    let mut t5355: f32 = 0.0;
    let mut t5356: f32 = 0.0;
    let mut t5357: f32 = 0.0;
    let mut t5358: f32 = 0.0;
    let mut t5359: f32 = 0.0;
    let mut t5360: f32 = 0.0;
    let mut t5361: f32 = 0.0;
    let mut t5362: f32 = 0.0;
    let mut t5363: f32 = 0.0;
    let mut t5364: f32 = 0.0;
    let mut t5365: f32 = 0.0;
    let mut t5366: f32 = 0.0;
    let mut t5367: f32 = 0.0;
    let mut t5368: f32 = 0.0;
    let mut t5369: f32 = 0.0;
    let mut t5370: f32 = 0.0;
    let mut t5371: f32 = 0.0;
    let mut t5372: f32 = 0.0;
    let mut t5373: f32 = 0.0;
    let mut t5374: f32 = 0.0;
    let mut t5375: f32 = 0.0;
    let mut t5376: f32 = 0.0;
    let mut t5377: f32 = 0.0;
    let mut t5378: f32 = 0.0;
    let mut t5379: f32 = 0.0;
    let mut t5380: f32 = 0.0;
    let mut t5381: f32 = 0.0;
    let mut t5382: f32 = 0.0;
    let mut t5383: f32 = 0.0;
    let mut t5384: f32 = 0.0;
    let mut t5385: f32 = 0.0;
    let mut t5386: f32 = 0.0;
    let mut t5387: f32 = 0.0;
    let mut t5388: f32 = 0.0;
    let mut t5389: f32 = 0.0;
    let mut t5390: f32 = 0.0;
    let mut t5391: f32 = 0.0;
    let mut t5392: f32 = 0.0;
    let mut t5393: f32 = 0.0;
    let mut t5394: f32 = 0.0;
    let mut t5395: f32 = 0.0;
    let mut t5396: f32 = 0.0;
    let mut t5397: f32 = 0.0;
    let mut t5398: f32 = 0.0;
    let mut t5399: f32 = 0.0;
    let mut t5400: f32 = 0.0;
    let mut t5401: f32 = 0.0;
    let mut t5402: f32 = 0.0;
    let mut t5403: f32 = 0.0;
    let mut t5404: f32 = 0.0;
    let mut t5405: f32 = 0.0;
    let mut t5406: f32 = 0.0;
    let mut t5407: f32 = 0.0;
    let mut t5339: bool = false;
    let mut t5344: bool = false;
    let mut t5340: f32 = 0.0;
    let mut t5341: f32 = 0.0;
    let mut t5342: f32 = 0.0;
    let mut t5345: f32 = 0.0;
    let mut t5346: f32 = 0.0;
    let mut t5347: f32 = 0.0;
    t5290 = (v.vec(4)[0] - other.vec(4)[0]);
    t5291 = (v.vec(4)[1] - other.vec(4)[1]);
    t5292 = (v.vec(4)[2] - other.vec(4)[2]);
    t5293 = v.get(48);
    t5294 = (t5293 + 8.5_f32);
    t5295 = (t5290 * t5290);
    t5296 = (t5292 * t5292);
    t5297 = (t5294 * t5294);
    t5298 = (t5295 + t5296);
    t5299 = !(t5297 > t5298);
    if t5299 {
    } else {
        t5300 = other.get(16);
        t5301 = other.get(20);
        t5302 = other.get(24);
        scratch[0] = t5300;
        scratch[1] = t5301;
        scratch[2] = t5302;
        t5303 = (t5301 * 0.0_f32);
        t5304 = (t5300 * 0.0_f32);
        t5305 = (t5302 * 0.0_f32);
        t5306 = (t5302 - t5303);
        t5307 = (t5303 - t5300);
        t5308 = (t5304 - t5305);
        t5309 = (t5306 * t5306);
        t5310 = (t5308 * t5308);
        t5311 = (t5310 + t5309);
        t5312 = (t5307 * t5307);
        t5313 = (t5311 + t5312);
        t5314 = sqrt(t5313);
        t5315 = (t5314 + 0.0010000000474974513_f32);
        t5316 = (t5306 / t5315);
        t5317 = (t5308 / t5315);
        t5318 = (t5307 / t5315);
        t5319 = (t5316 * t5301);
        t5320 = (t5316 * t5302);
        t5321 = (t5318 * t5301);
        t5322 = (t5317 * t5300);
        t5323 = (t5322 - t5319);
        t5324 = (t5318 * t5300);
        t5325 = (t5320 - t5324);
        t5326 = (t5317 * t5302);
        t5327 = (t5321 - t5326);
        t5328 = (t5291 * t5301);
        t5329 = (t5290 * t5316);
        t5330 = (t5291 * t5317);
        t5331 = (t5290 * t5300);
        t5332 = (t5330 + t5329);
        t5333 = (t5331 + t5328);
        t5334 = (t5292 * t5302);
        t5335 = (t5292 * t5318);
        t5336 = (t5333 + t5334);
        t5337 = (t5332 + t5335);
        t5338 = !(t5337 > -3.0_f32);
        if t5338 {
        } else {
            t5339 = !(3.0_f32 > t5337);
            if t5339 {
            } else {
                t5340 = other.get(4);
                t5341 = other.get(8);
                t5342 = other.get(12);
                plane(v, [t5340, t5341, t5342], [t5300, t5301, t5302], 3.0_f32);
            }
        }
        t5343 = !(t5336 > -3.0_f32);
        if t5343 {
        } else {
            t5344 = !(3.0_f32 > t5336);
            if t5344 {
            } else {
                t5345 = other.get(4);
                t5346 = other.get(8);
                t5347 = other.get(12);
                plane(v, [t5345, t5346, t5347], [t5316, t5317, t5318], 3.0_f32);
            }
        }
        t5348 = (t5300 * 3.0_f32);
        t5349 = (t5301 * 3.0_f32);
        t5350 = (t5302 * 3.0_f32);
        t5351 = (t5316 * 3.0_f32);
        t5352 = (t5317 * 3.0_f32);
        t5353 = (t5318 * 3.0_f32);
        t5354 = other.get(4);
        t5355 = (t5351 + t5354);
        t5356 = other.get(8);
        t5357 = (t5352 + t5356);
        t5358 = other.get(12);
        t5359 = (t5353 + t5358);
        t5360 = (t5348 + t5355);
        t5361 = (t5349 + t5357);
        t5362 = (t5350 + t5359);
        line(v, [t5360, t5361, t5362], [t5327, t5325, t5323], 0.0_f32);
        t5363 = (t5300 * 3.0_f32);
        t5364 = (t5301 * 3.0_f32);
        t5365 = (t5302 * 3.0_f32);
        t5366 = (t5316 * 3.0_f32);
        t5367 = (t5317 * 3.0_f32);
        t5368 = (t5318 * 3.0_f32);
        t5369 = other.get(4);
        t5370 = (t5369 - t5366);
        t5371 = other.get(8);
        t5372 = (t5371 - t5367);
        t5373 = other.get(12);
        t5374 = (t5373 - t5368);
        t5375 = (t5363 + t5370);
        t5376 = (t5364 + t5372);
        t5377 = (t5365 + t5374);
        line(v, [t5375, t5376, t5377], [t5327, t5325, t5323], 0.0_f32);
        t5378 = (t5300 * 3.0_f32);
        t5379 = (t5301 * 3.0_f32);
        t5380 = (t5302 * 3.0_f32);
        t5381 = (t5316 * 3.0_f32);
        t5382 = (t5317 * 3.0_f32);
        t5383 = (t5318 * 3.0_f32);
        t5384 = other.get(4);
        t5385 = (t5381 + t5384);
        t5386 = other.get(8);
        t5387 = (t5382 + t5386);
        t5388 = other.get(12);
        t5389 = (t5383 + t5388);
        t5390 = (t5385 - t5378);
        t5391 = (t5387 - t5379);
        t5392 = (t5389 - t5380);
        line(v, [t5390, t5391, t5392], [t5327, t5325, t5323], 0.0_f32);
        t5393 = (t5300 * 3.0_f32);
        t5394 = (t5301 * 3.0_f32);
        t5395 = (t5302 * 3.0_f32);
        t5396 = (t5316 * 3.0_f32);
        t5397 = (t5317 * 3.0_f32);
        t5398 = (t5318 * 3.0_f32);
        t5399 = other.get(4);
        t5400 = (t5399 - t5396);
        t5401 = other.get(8);
        t5402 = (t5401 - t5397);
        t5403 = other.get(12);
        t5404 = (t5403 - t5398);
        t5405 = (t5400 - t5393);
        t5406 = (t5402 - t5394);
        t5407 = (t5404 - t5395);
        line(v, [t5405, t5406, t5407], [t5327, t5325, t5323], 0.0_f32);
    }
}
fn kind_29(v: &mut ObjectRecord, other: &mut ObjectRecord, scratch: &mut V3) {
    let mut t5411: f32 = 0.0;
    let mut t5412: f32 = 0.0;
    let mut t5413: f32 = 0.0;
    let mut t5414: f32 = 0.0;
    let mut t5415: f32 = 0.0;
    let mut t5416: f32 = 0.0;
    let mut t5417: f32 = 0.0;
    let mut t5418: f32 = 0.0;
    let mut t5419: f32 = 0.0;
    let mut t5420: bool = false;
    let mut t5421: f32 = 0.0;
    let mut t5422: f32 = 0.0;
    let mut t5423: f32 = 0.0;
    let mut t5424: f32 = 0.0;
    let mut t5425: f32 = 0.0;
    let mut t5426: f32 = 0.0;
    let mut t5427: f32 = 0.0;
    let mut t5428: f32 = 0.0;
    let mut t5429: f32 = 0.0;
    let mut t5430: f32 = 0.0;
    let mut t5431: f32 = 0.0;
    let mut t5432: f32 = 0.0;
    let mut t5433: f32 = 0.0;
    let mut t5434: f32 = 0.0;
    let mut t5435: f32 = 0.0;
    let mut t5436: f32 = 0.0;
    let mut t5437: f32 = 0.0;
    let mut t5438: f32 = 0.0;
    let mut t5439: f32 = 0.0;
    let mut t5440: f32 = 0.0;
    let mut t5441: f32 = 0.0;
    let mut t5442: f32 = 0.0;
    let mut t5443: f32 = 0.0;
    let mut t5444: f32 = 0.0;
    let mut t5445: f32 = 0.0;
    let mut t5446: f32 = 0.0;
    let mut t5447: f32 = 0.0;
    let mut t5448: f32 = 0.0;
    let mut t5449: f32 = 0.0;
    let mut t5450: f32 = 0.0;
    let mut t5451: f32 = 0.0;
    let mut t5452: f32 = 0.0;
    let mut t5453: f32 = 0.0;
    let mut t5454: f32 = 0.0;
    let mut t5455: f32 = 0.0;
    let mut t5456: f32 = 0.0;
    let mut t5457: f32 = 0.0;
    let mut t5458: f32 = 0.0;
    let mut t5459: bool = false;
    let mut t5474: bool = false;
    let mut t5493: f32 = 0.0;
    let mut t5494: f32 = 0.0;
    let mut t5495: f32 = 0.0;
    let mut t5496: f32 = 0.0;
    let mut t5497: f32 = 0.0;
    let mut t5498: f32 = 0.0;
    let mut t5499: f32 = 0.0;
    let mut t5500: f32 = 0.0;
    let mut t5501: f32 = 0.0;
    let mut t5502: f32 = 0.0;
    let mut t5503: f32 = 0.0;
    let mut t5504: f32 = 0.0;
    let mut t5505: f32 = 0.0;
    let mut t5506: f32 = 0.0;
    let mut t5507: f32 = 0.0;
    let mut t5509: f32 = 0.0;
    let mut t5510: f32 = 0.0;
    let mut t5511: f32 = 0.0;
    let mut t5512: f32 = 0.0;
    let mut t5513: f32 = 0.0;
    let mut t5514: f32 = 0.0;
    let mut t5515: f32 = 0.0;
    let mut t5516: f32 = 0.0;
    let mut t5517: f32 = 0.0;
    let mut t5460: bool = false;
    let mut t5475: f32 = 0.0;
    let mut t5476: f32 = 0.0;
    let mut t5477: f32 = 0.0;
    let mut t5478: f32 = 0.0;
    let mut t5479: f32 = 0.0;
    let mut t5480: f32 = 0.0;
    let mut t5481: f32 = 0.0;
    let mut t5482: f32 = 0.0;
    let mut t5483: f32 = 0.0;
    let mut t5484: f32 = 0.0;
    let mut t5485: f32 = 0.0;
    let mut t5486: f32 = 0.0;
    let mut t5487: f32 = 0.0;
    let mut t5488: f32 = 0.0;
    let mut t5489: f32 = 0.0;
    let mut t5461: bool = false;
    let mut t5465: f32 = 0.0;
    let mut t5466: f32 = 0.0;
    let mut t5467: f32 = 0.0;
    let mut t5468: f32 = 0.0;
    let mut t5469: f32 = 0.0;
    let mut t5470: f32 = 0.0;
    let mut t5471: f32 = 0.0;
    let mut t5472: f32 = 0.0;
    let mut t5473: f32 = 0.0;
    let mut t5462: f32 = 0.0;
    let mut t5463: f32 = 0.0;
    let mut t5464: f32 = 0.0;
    t5411 = (v.vec(4)[0] - other.vec(4)[0]);
    t5412 = (v.vec(4)[1] - other.vec(4)[1]);
    t5413 = (v.vec(4)[2] - other.vec(4)[2]);
    t5414 = v.get(48);
    t5415 = (t5414 + 3.0_f32);
    t5416 = (t5411 * t5411);
    t5417 = (t5413 * t5413);
    t5418 = (t5415 * t5415);
    t5419 = (t5416 + t5417);
    t5420 = !(t5418 > t5419);
    if t5420 {
    } else {
        t5421 = other.get(16);
        t5422 = other.get(20);
        t5423 = other.get(24);
        scratch[0] = t5421;
        scratch[1] = t5422;
        t5424 = (t5422 * 0.0_f32);
        scratch[2] = t5423;
        t5425 = (t5421 * 0.0_f32);
        t5426 = (t5424 - t5421);
        t5427 = (t5423 - t5424);
        t5428 = (t5423 * 0.0_f32);
        t5429 = (t5425 - t5428);
        t5430 = (t5426 * t5426);
        t5431 = (t5427 * t5427);
        t5432 = (t5429 * t5429);
        t5433 = (t5431 + t5432);
        t5434 = (t5433 + t5430);
        t5435 = sqrt(t5434);
        t5436 = (t5435 + 0.0010000000474974513_f32);
        t5437 = (t5427 / t5436);
        t5438 = (t5429 / t5436);
        t5439 = (t5426 / t5436);
        t5440 = (t5437 * t5422);
        t5441 = (t5438 * t5421);
        t5442 = (t5437 * t5423);
        t5443 = (t5441 - t5440);
        t5444 = (t5439 * t5421);
        t5445 = (t5439 * t5422);
        t5446 = (t5442 - t5444);
        t5447 = (t5438 * t5423);
        t5448 = (t5445 - t5447);
        t5449 = (t5411 * t5421);
        t5450 = (t5412 * t5422);
        t5451 = (t5449 + t5450);
        t5452 = (t5412 * t5446);
        t5453 = (t5413 * t5423);
        t5454 = (t5451 + t5453);
        t5455 = (t5448 * t5411);
        t5456 = (t5455 + t5452);
        t5457 = (t5413 * t5443);
        t5458 = (t5456 + t5457);
        t5459 = !(t5454 > -3.0_f32);
        if t5459 {
        } else {
            t5460 = !(3.0_f32 > t5454);
            if t5460 {
            } else {
                t5461 = !(0.800000011920929_f32 > t5458);
                if t5461 {
                } else {
                    t5462 = other.get(4);
                    t5463 = other.get(8);
                    t5464 = other.get(12);
                    plane(
                        v,
                        [t5462, t5463, t5464],
                        [t5437, t5438, t5439],
                        0.20000000298023224_f32,
                    );
                }
                t5465 = (t5446 * 0.800000011920929_f32);
                t5466 = other.get(4);
                t5467 = (t5448 * 0.800000011920929_f32);
                t5468 = (t5443 * 0.800000011920929_f32);
                t5469 = other.get(8);
                t5470 = (t5466 + t5467);
                t5471 = other.get(12);
                t5472 = (t5469 + t5465);
                t5473 = (t5471 + t5468);
                line(
                    v,
                    [t5470, t5472, t5473],
                    [t5421, t5422, t5423],
                    0.20000000298023224_f32,
                );
            }
        }
        t5474 = !(0.800000011920929_f32 > t5458);
        if t5474 {
        } else {
            t5475 = (t5421 * 2.5999999046325684_f32);
            t5476 = (t5422 * 2.5999999046325684_f32);
            t5477 = (t5423 * 2.5999999046325684_f32);
            t5478 = other.get(4);
            t5479 = (t5475 + t5478);
            t5480 = other.get(8);
            t5481 = (t5480 + t5476);
            t5482 = other.get(12);
            t5483 = (t5482 + t5477);
            line(
                v,
                [t5479, t5481, t5483],
                [t5448, t5446, t5443],
                0.20000000298023224_f32,
            );
            t5484 = other.get(4);
            t5485 = other.get(8);
            t5486 = other.get(12);
            t5487 = (t5484 - t5475);
            t5488 = (t5485 - t5476);
            t5489 = (t5486 - t5477);
            line(
                v,
                [t5487, t5488, t5489],
                [t5448, t5446, t5443],
                0.20000000298023224_f32,
            );
        }
        t5493 = (t5421 * 2.5999999046325684_f32);
        t5494 = (t5423 * 2.5999999046325684_f32);
        t5495 = (t5422 * 2.5999999046325684_f32);
        t5496 = (t5448 * 0.800000011920929_f32);
        t5497 = (t5446 * 0.800000011920929_f32);
        t5498 = (t5443 * 0.800000011920929_f32);
        t5499 = other.get(4);
        t5500 = (t5496 + t5499);
        t5501 = other.get(12);
        t5502 = (t5501 + t5498);
        t5503 = other.get(8);
        t5504 = (t5503 + t5497);
        t5505 = (t5500 + t5493);
        t5506 = (t5502 + t5494);
        t5507 = (t5504 + t5495);
        point(v, [t5505, t5507, t5506], 0.20000000298023224_f32, 1.0_f32);
        t5509 = other.get(4);
        t5510 = other.get(8);
        t5511 = other.get(12);
        t5512 = (t5509 + t5496);
        t5513 = (t5510 + t5497);
        t5514 = (t5511 + t5498);
        t5515 = (t5512 - t5493);
        t5516 = (t5513 - t5495);
        t5517 = (t5514 - t5494);
        point(v, [t5515, t5516, t5517], 0.20000000298023224_f32, 1.0_f32);
    }
}
fn kind_30(v: &mut ObjectRecord, other: &mut ObjectRecord, scratch: &mut V3) {
    let mut t5522: f32 = 0.0;
    let mut t5523: f32 = 0.0;
    let mut t5524: f32 = 0.0;
    let mut t5525: f32 = 0.0;
    let mut t5526: f32 = 0.0;
    let mut t5527: f32 = 0.0;
    let mut t5528: f32 = 0.0;
    let mut t5529: f32 = 0.0;
    let mut t5530: f32 = 0.0;
    let mut t5531: bool = false;
    let mut t5532: f32 = 0.0;
    let mut t5533: f32 = 0.0;
    let mut t5534: f32 = 0.0;
    let mut t5535: f32 = 0.0;
    let mut t5536: f32 = 0.0;
    let mut t5537: f32 = 0.0;
    let mut t5538: f32 = 0.0;
    let mut t5539: f32 = 0.0;
    let mut t5540: f32 = 0.0;
    let mut t5541: f32 = 0.0;
    let mut t5542: f32 = 0.0;
    let mut t5543: f32 = 0.0;
    let mut t5544: f32 = 0.0;
    let mut t5545: f32 = 0.0;
    let mut t5546: f32 = 0.0;
    let mut t5547: f32 = 0.0;
    let mut t5548: f32 = 0.0;
    let mut t5549: f32 = 0.0;
    let mut t5550: f32 = 0.0;
    let mut t5551: f32 = 0.0;
    let mut t5552: f32 = 0.0;
    let mut t5553: f32 = 0.0;
    let mut t5554: f32 = 0.0;
    let mut t5555: f32 = 0.0;
    let mut t5556: f32 = 0.0;
    let mut t5557: f32 = 0.0;
    let mut t5558: f32 = 0.0;
    let mut t5559: f32 = 0.0;
    let mut t5560: f32 = 0.0;
    let mut t5561: f32 = 0.0;
    let mut t5562: f32 = 0.0;
    let mut t5563: f32 = 0.0;
    let mut t5564: f32 = 0.0;
    let mut t5565: f32 = 0.0;
    let mut t5566: f32 = 0.0;
    let mut t5567: f32 = 0.0;
    let mut t5568: f32 = 0.0;
    let mut t5569: f32 = 0.0;
    let mut t5570: f32 = 0.0;
    let mut t5571: f32 = 0.0;
    let mut t5572: f32 = 0.0;
    let mut t5573: f32 = 0.0;
    let mut t5574: f32 = 0.0;
    let mut t5575: bool = false;
    let mut t5600: bool = false;
    let mut t5678: bool = false;
    let mut t5824: bool = false;
    let mut t5970: bool = false;
    let mut t5576: f32 = 0.0;
    let mut t5577: f32 = 0.0;
    let mut t5578: f32 = 0.0;
    let mut t5579: f32 = 0.0;
    let mut t5580: f32 = 0.0;
    let mut t5581: f32 = 0.0;
    let mut t5582: f32 = 0.0;
    let mut t5583: f32 = 0.0;
    let mut t5584: f32 = 0.0;
    let mut t5585: f32 = 0.0;
    let mut t5586: f32 = 0.0;
    let mut t5587: f32 = 0.0;
    let mut t5588: f32 = 0.0;
    let mut t5589: f32 = 0.0;
    let mut t5590: f32 = 0.0;
    let mut t5591: f32 = 0.0;
    let mut t5592: f32 = 0.0;
    let mut t5593: f32 = 0.0;
    let mut t5594: f32 = 0.0;
    let mut t5595: f32 = 0.0;
    let mut t5596: f32 = 0.0;
    let mut t5597: f32 = 0.0;
    let mut t5598: f32 = 0.0;
    let mut t5599: f32 = 0.0;
    let mut t5601: bool = false;
    let mut t5679: bool = false;
    let mut t5825: bool = false;
    let mut t5971: f32 = 0.0;
    let mut t5972: f32 = 0.0;
    let mut t5973: f32 = 0.0;
    let mut t5974: f32 = 0.0;
    let mut t5975: f32 = 0.0;
    let mut t5976: f32 = 0.0;
    let mut t5977: f32 = 0.0;
    let mut t5978: f32 = 0.0;
    let mut t5979: f32 = 0.0;
    let mut t5980: f32 = 0.0;
    let mut t5981: f32 = 0.0;
    let mut t5982: f32 = 0.0;
    let mut t5983: f32 = 0.0;
    let mut t5984: f32 = 0.0;
    let mut t5985: f32 = 0.0;
    let mut t5986: f32 = 0.0;
    let mut t5987: f32 = 0.0;
    let mut t5988: f32 = 0.0;
    let mut t5989: f32 = 0.0;
    let mut t5990: f32 = 0.0;
    let mut t5991: f32 = 0.0;
    let mut t5992: f32 = 0.0;
    let mut t5993: f32 = 0.0;
    let mut t5994: f32 = 0.0;
    let mut t5602: bool = false;
    let mut t5607: bool = false;
    let mut t5618: f32 = 0.0;
    let mut t5619: f32 = 0.0;
    let mut t5620: f32 = 0.0;
    let mut t5621: f32 = 0.0;
    let mut t5622: f32 = 0.0;
    let mut t5623: f32 = 0.0;
    let mut t5624: f32 = 0.0;
    let mut t5625: f32 = 0.0;
    let mut t5626: f32 = 0.0;
    let mut t5627: f32 = 0.0;
    let mut t5628: f32 = 0.0;
    let mut t5629: f32 = 0.0;
    let mut t5630: f32 = 0.0;
    let mut t5631: f32 = 0.0;
    let mut t5632: f32 = 0.0;
    let mut t5633: f32 = 0.0;
    let mut t5634: f32 = 0.0;
    let mut t5635: f32 = 0.0;
    let mut t5636: f32 = 0.0;
    let mut t5637: f32 = 0.0;
    let mut t5638: f32 = 0.0;
    let mut t5639: f32 = 0.0;
    let mut t5640: f32 = 0.0;
    let mut t5641: f32 = 0.0;
    let mut t5642: f32 = 0.0;
    let mut t5643: f32 = 0.0;
    let mut t5644: f32 = 0.0;
    let mut t5645: f32 = 0.0;
    let mut t5646: f32 = 0.0;
    let mut t5647: f32 = 0.0;
    let mut t5648: f32 = 0.0;
    let mut t5649: f32 = 0.0;
    let mut t5650: f32 = 0.0;
    let mut t5651: f32 = 0.0;
    let mut t5652: f32 = 0.0;
    let mut t5653: f32 = 0.0;
    let mut t5654: f32 = 0.0;
    let mut t5655: f32 = 0.0;
    let mut t5656: f32 = 0.0;
    let mut t5657: f32 = 0.0;
    let mut t5658: f32 = 0.0;
    let mut t5659: f32 = 0.0;
    let mut t5660: f32 = 0.0;
    let mut t5661: f32 = 0.0;
    let mut t5662: f32 = 0.0;
    let mut t5663: f32 = 0.0;
    let mut t5664: f32 = 0.0;
    let mut t5665: f32 = 0.0;
    let mut t5666: f32 = 0.0;
    let mut t5667: f32 = 0.0;
    let mut t5668: f32 = 0.0;
    let mut t5669: f32 = 0.0;
    let mut t5670: f32 = 0.0;
    let mut t5671: f32 = 0.0;
    let mut t5672: f32 = 0.0;
    let mut t5673: f32 = 0.0;
    let mut t5674: f32 = 0.0;
    let mut t5675: f32 = 0.0;
    let mut t5676: f32 = 0.0;
    let mut t5677: f32 = 0.0;
    let mut t5680: f32 = 0.0;
    let mut t5681: f32 = 0.0;
    let mut t5682: f32 = 0.0;
    let mut t5683: bool = false;
    let mut t5693: bool = false;
    let mut t5716: f32 = 0.0;
    let mut t5717: f32 = 0.0;
    let mut t5718: f32 = 0.0;
    let mut t5719: f32 = 0.0;
    let mut t5720: f32 = 0.0;
    let mut t5721: f32 = 0.0;
    let mut t5722: f32 = 0.0;
    let mut t5723: f32 = 0.0;
    let mut t5724: f32 = 0.0;
    let mut t5725: f32 = 0.0;
    let mut t5726: f32 = 0.0;
    let mut t5727: f32 = 0.0;
    let mut t5728: f32 = 0.0;
    let mut t5729: f32 = 0.0;
    let mut t5730: f32 = 0.0;
    let mut t5731: f32 = 0.0;
    let mut t5732: f32 = 0.0;
    let mut t5733: f32 = 0.0;
    let mut t5734: f32 = 0.0;
    let mut t5735: f32 = 0.0;
    let mut t5736: f32 = 0.0;
    let mut t5737: f32 = 0.0;
    let mut t5738: f32 = 0.0;
    let mut t5739: f32 = 0.0;
    let mut t5740: f32 = 0.0;
    let mut t5741: f32 = 0.0;
    let mut t5742: f32 = 0.0;
    let mut t5743: f32 = 0.0;
    let mut t5744: f32 = 0.0;
    let mut t5745: f32 = 0.0;
    let mut t5746: f32 = 0.0;
    let mut t5747: f32 = 0.0;
    let mut t5748: f32 = 0.0;
    let mut t5749: f32 = 0.0;
    let mut t5750: f32 = 0.0;
    let mut t5751: f32 = 0.0;
    let mut t5752: f32 = 0.0;
    let mut t5753: f32 = 0.0;
    let mut t5754: f32 = 0.0;
    let mut t5755: f32 = 0.0;
    let mut t5756: f32 = 0.0;
    let mut t5757: f32 = 0.0;
    let mut t5758: f32 = 0.0;
    let mut t5759: f32 = 0.0;
    let mut t5760: f32 = 0.0;
    let mut t5761: f32 = 0.0;
    let mut t5762: f32 = 0.0;
    let mut t5763: f32 = 0.0;
    let mut t5764: f32 = 0.0;
    let mut t5765: f32 = 0.0;
    let mut t5766: f32 = 0.0;
    let mut t5767: f32 = 0.0;
    let mut t5768: f32 = 0.0;
    let mut t5769: f32 = 0.0;
    let mut t5770: f32 = 0.0;
    let mut t5771: f32 = 0.0;
    let mut t5772: f32 = 0.0;
    let mut t5773: f32 = 0.0;
    let mut t5774: f32 = 0.0;
    let mut t5775: f32 = 0.0;
    let mut t5776: f32 = 0.0;
    let mut t5777: f32 = 0.0;
    let mut t5778: f32 = 0.0;
    let mut t5779: f32 = 0.0;
    let mut t5780: f32 = 0.0;
    let mut t5781: f32 = 0.0;
    let mut t5782: f32 = 0.0;
    let mut t5783: f32 = 0.0;
    let mut t5784: f32 = 0.0;
    let mut t5785: f32 = 0.0;
    let mut t5786: f32 = 0.0;
    let mut t5787: f32 = 0.0;
    let mut t5788: f32 = 0.0;
    let mut t5789: f32 = 0.0;
    let mut t5790: f32 = 0.0;
    let mut t5791: f32 = 0.0;
    let mut t5792: f32 = 0.0;
    let mut t5793: f32 = 0.0;
    let mut t5794: f32 = 0.0;
    let mut t5795: f32 = 0.0;
    let mut t5796: f32 = 0.0;
    let mut t5797: f32 = 0.0;
    let mut t5798: f32 = 0.0;
    let mut t5799: f32 = 0.0;
    let mut t5800: f32 = 0.0;
    let mut t5801: f32 = 0.0;
    let mut t5802: f32 = 0.0;
    let mut t5803: f32 = 0.0;
    let mut t5804: f32 = 0.0;
    let mut t5805: f32 = 0.0;
    let mut t5806: f32 = 0.0;
    let mut t5807: f32 = 0.0;
    let mut t5808: f32 = 0.0;
    let mut t5809: f32 = 0.0;
    let mut t5810: f32 = 0.0;
    let mut t5811: f32 = 0.0;
    let mut t5812: f32 = 0.0;
    let mut t5813: f32 = 0.0;
    let mut t5814: f32 = 0.0;
    let mut t5815: f32 = 0.0;
    let mut t5816: f32 = 0.0;
    let mut t5817: f32 = 0.0;
    let mut t5818: f32 = 0.0;
    let mut t5819: f32 = 0.0;
    let mut t5820: f32 = 0.0;
    let mut t5821: f32 = 0.0;
    let mut t5822: f32 = 0.0;
    let mut t5823: f32 = 0.0;
    let mut t5826: f32 = 0.0;
    let mut t5827: f32 = 0.0;
    let mut t5828: f32 = 0.0;
    let mut t5829: bool = false;
    let mut t5835: f64 = 0.0;
    let mut t5837: bool = false;
    let mut t5862: f32 = 0.0;
    let mut t5863: f32 = 0.0;
    let mut t5864: f32 = 0.0;
    let mut t5865: f32 = 0.0;
    let mut t5866: f32 = 0.0;
    let mut t5867: f32 = 0.0;
    let mut t5868: f32 = 0.0;
    let mut t5869: f32 = 0.0;
    let mut t5870: f32 = 0.0;
    let mut t5871: f32 = 0.0;
    let mut t5872: f32 = 0.0;
    let mut t5873: f32 = 0.0;
    let mut t5874: f32 = 0.0;
    let mut t5875: f32 = 0.0;
    let mut t5876: f32 = 0.0;
    let mut t5877: f32 = 0.0;
    let mut t5878: f32 = 0.0;
    let mut t5879: f32 = 0.0;
    let mut t5880: f32 = 0.0;
    let mut t5881: f32 = 0.0;
    let mut t5882: f32 = 0.0;
    let mut t5883: f32 = 0.0;
    let mut t5884: f32 = 0.0;
    let mut t5885: f32 = 0.0;
    let mut t5886: f32 = 0.0;
    let mut t5887: f32 = 0.0;
    let mut t5888: f32 = 0.0;
    let mut t5889: f32 = 0.0;
    let mut t5890: f32 = 0.0;
    let mut t5891: f32 = 0.0;
    let mut t5892: f32 = 0.0;
    let mut t5893: f32 = 0.0;
    let mut t5894: f32 = 0.0;
    let mut t5895: f32 = 0.0;
    let mut t5896: f32 = 0.0;
    let mut t5897: f32 = 0.0;
    let mut t5898: f32 = 0.0;
    let mut t5899: f32 = 0.0;
    let mut t5900: f32 = 0.0;
    let mut t5901: f32 = 0.0;
    let mut t5902: f32 = 0.0;
    let mut t5903: f32 = 0.0;
    let mut t5904: f32 = 0.0;
    let mut t5905: f32 = 0.0;
    let mut t5906: f32 = 0.0;
    let mut t5907: f32 = 0.0;
    let mut t5908: f32 = 0.0;
    let mut t5909: f32 = 0.0;
    let mut t5910: f32 = 0.0;
    let mut t5911: f32 = 0.0;
    let mut t5912: f32 = 0.0;
    let mut t5913: f32 = 0.0;
    let mut t5914: f32 = 0.0;
    let mut t5915: f32 = 0.0;
    let mut t5916: f32 = 0.0;
    let mut t5917: f32 = 0.0;
    let mut t5918: f32 = 0.0;
    let mut t5919: f32 = 0.0;
    let mut t5920: f32 = 0.0;
    let mut t5921: f32 = 0.0;
    let mut t5922: f32 = 0.0;
    let mut t5923: f32 = 0.0;
    let mut t5924: f32 = 0.0;
    let mut t5925: f32 = 0.0;
    let mut t5926: f32 = 0.0;
    let mut t5927: f32 = 0.0;
    let mut t5928: f32 = 0.0;
    let mut t5929: f32 = 0.0;
    let mut t5930: f32 = 0.0;
    let mut t5931: f32 = 0.0;
    let mut t5932: f32 = 0.0;
    let mut t5933: f32 = 0.0;
    let mut t5934: f32 = 0.0;
    let mut t5935: f32 = 0.0;
    let mut t5936: f32 = 0.0;
    let mut t5937: f32 = 0.0;
    let mut t5938: f32 = 0.0;
    let mut t5939: f32 = 0.0;
    let mut t5940: f32 = 0.0;
    let mut t5941: f32 = 0.0;
    let mut t5942: f32 = 0.0;
    let mut t5943: f32 = 0.0;
    let mut t5944: f32 = 0.0;
    let mut t5945: f32 = 0.0;
    let mut t5946: f32 = 0.0;
    let mut t5947: f32 = 0.0;
    let mut t5948: f32 = 0.0;
    let mut t5949: f32 = 0.0;
    let mut t5950: f32 = 0.0;
    let mut t5951: f32 = 0.0;
    let mut t5952: f32 = 0.0;
    let mut t5953: f32 = 0.0;
    let mut t5954: f32 = 0.0;
    let mut t5955: f32 = 0.0;
    let mut t5956: f32 = 0.0;
    let mut t5957: f32 = 0.0;
    let mut t5958: f32 = 0.0;
    let mut t5959: f32 = 0.0;
    let mut t5960: f32 = 0.0;
    let mut t5961: f32 = 0.0;
    let mut t5962: f32 = 0.0;
    let mut t5963: f32 = 0.0;
    let mut t5964: f32 = 0.0;
    let mut t5965: f32 = 0.0;
    let mut t5966: f32 = 0.0;
    let mut t5967: f32 = 0.0;
    let mut t5968: f32 = 0.0;
    let mut t5969: f32 = 0.0;
    let mut t5603: bool = false;
    let mut t5608: bool = false;
    let mut t5684: f64 = 0.0;
    let mut t5686: f64 = 0.0;
    let mut t5688: f64 = 0.0;
    let mut t5689: bool = false;
    let mut t5694: bool = false;
    let mut t5830: f32 = 0.0;
    let mut t5831: bool = false;
    let mut t5838: f64 = 0.0;
    let mut t5840: bool = false;
    let mut t5604: f32 = 0.0;
    let mut t5605: f32 = 0.0;
    let mut t5606: f32 = 0.0;
    let mut t5609: f32 = 0.0;
    let mut t5610: f32 = 0.0;
    let mut t5611: f32 = 0.0;
    let mut t5612: f32 = 0.0;
    let mut t5613: f32 = 0.0;
    let mut t5614: f32 = 0.0;
    let mut t5615: f32 = 0.0;
    let mut t5616: f32 = 0.0;
    let mut t5617: f32 = 0.0;
    let mut t5690: f32 = 0.0;
    let mut t5691: f32 = 0.0;
    let mut t5692: f32 = 0.0;
    let mut t5695: f32 = 0.0;
    let mut t5696: f32 = 0.0;
    let mut t5697: f32 = 0.0;
    let mut t5698: f32 = 0.0;
    let mut t5699: f32 = 0.0;
    let mut t5700: f32 = 0.0;
    let mut t5701: f32 = 0.0;
    let mut t5702: f32 = 0.0;
    let mut t5703: f32 = 0.0;
    let mut t5704: f32 = 0.0;
    let mut t5705: f32 = 0.0;
    let mut t5706: f32 = 0.0;
    let mut t5707: f32 = 0.0;
    let mut t5708: f32 = 0.0;
    let mut t5709: f32 = 0.0;
    let mut t5710: f32 = 0.0;
    let mut t5711: f32 = 0.0;
    let mut t5712: f32 = 0.0;
    let mut t5713: f32 = 0.0;
    let mut t5714: f32 = 0.0;
    let mut t5715: f32 = 0.0;
    let mut t5832: f32 = 0.0;
    let mut t5833: f32 = 0.0;
    let mut t5834: f32 = 0.0;
    let mut t5841: f32 = 0.0;
    let mut t5842: f32 = 0.0;
    let mut t5843: f32 = 0.0;
    let mut t5844: f32 = 0.0;
    let mut t5845: f32 = 0.0;
    let mut t5846: f32 = 0.0;
    let mut t5847: f32 = 0.0;
    let mut t5848: f32 = 0.0;
    let mut t5849: f32 = 0.0;
    let mut t5850: f32 = 0.0;
    let mut t5851: f32 = 0.0;
    let mut t5852: f32 = 0.0;
    let mut t5853: f32 = 0.0;
    let mut t5854: f32 = 0.0;
    let mut t5855: f32 = 0.0;
    let mut t5856: f32 = 0.0;
    let mut t5857: f32 = 0.0;
    let mut t5858: f32 = 0.0;
    let mut t5859: f32 = 0.0;
    let mut t5860: f32 = 0.0;
    let mut t5861: f32 = 0.0;
    t5522 = (v.vec(4)[0] - other.vec(4)[0]);
    t5523 = (v.vec(4)[1] - other.vec(4)[1]);
    t5524 = (v.vec(4)[2] - other.vec(4)[2]);
    t5525 = v.get(48);
    t5526 = (t5525 + 20.5_f32);
    t5527 = (t5522 * t5522);
    t5528 = (t5524 * t5524);
    t5529 = (t5526 * t5526);
    t5530 = (t5527 + t5528);
    t5531 = !(t5529 > t5530);
    if t5531 {
    } else {
        t5532 = other.get(16);
        t5533 = other.get(20);
        scratch[0] = t5532;
        scratch[1] = t5533;
        t5534 = other.get(24);
        scratch[2] = t5534;
        t5535 = (t5533 * 0.0_f32);
        t5536 = (t5532 * 0.0_f32);
        t5537 = (t5534 * 0.0_f32);
        t5538 = (t5534 - t5535);
        t5539 = (t5535 - t5532);
        t5540 = (t5536 - t5537);
        t5541 = (t5538 * t5538);
        t5542 = (t5540 * t5540);
        t5543 = (t5542 + t5541);
        t5544 = (t5539 * t5539);
        t5545 = (t5543 + t5544);
        t5546 = sqrt(t5545);
        t5547 = (t5546 + 0.0010000000474974513_f32);
        t5548 = (t5538 / t5547);
        t5549 = (t5540 / t5547);
        t5550 = (t5539 / t5547);
        t5551 = (t5548 * t5533);
        t5552 = (t5548 * t5534);
        t5553 = (t5550 * t5533);
        t5554 = (t5549 * t5532);
        t5555 = (t5554 - t5551);
        t5556 = (t5550 * t5532);
        t5557 = (t5552 - t5556);
        t5558 = (t5549 * t5534);
        t5559 = (t5553 - t5558);
        t5560 = (t5522 * t5532);
        t5561 = (t5523 * t5533);
        t5562 = (t5560 + t5561);
        t5563 = (t5524 * t5534);
        t5564 = (t5562 + t5563);
        t5565 = (t5523 * t5557);
        t5566 = (t5522 * t5559);
        t5567 = (t5565 + t5566);
        t5568 = (t5522 * t5548);
        t5569 = (t5524 * t5555);
        t5570 = (t5523 * t5549);
        t5571 = (t5524 * t5550);
        t5572 = (t5567 + t5569);
        t5573 = (t5570 + t5568);
        t5574 = (t5573 + t5571);
        t5575 = !(8.5_f32 > t5572);
        if t5575 {
        } else {
            t5576 = other.get(16);
            t5577 = (t5576 * 10.0_f32);
            t5578 = other.get(20);
            t5579 = (t5578 * 10.0_f32);
            t5580 = other.get(24);
            t5581 = (t5580 * 10.0_f32);
            t5582 = other.get(4);
            t5583 = (t5582 - t5577);
            t5584 = other.get(8);
            t5585 = (t5584 - t5579);
            t5586 = other.get(12);
            t5587 = (t5586 - t5581);
            line(
                v,
                [t5583, t5585, t5587],
                [t5559, t5557, t5555],
                0.4000000059604645_f32,
            );
            t5588 = other.get(16);
            t5589 = (t5588 * 10.0_f32);
            t5590 = other.get(20);
            t5591 = (t5590 * 10.0_f32);
            t5592 = other.get(24);
            t5593 = (t5592 * 10.0_f32);
            t5594 = other.get(4);
            t5595 = (t5589 + t5594);
            t5596 = other.get(8);
            t5597 = (t5591 + t5596);
            t5598 = other.get(12);
            t5599 = (t5593 + t5598);
            line(
                v,
                [t5595, t5597, t5599],
                [t5559, t5557, t5555],
                0.4000000059604645_f32,
            );
        }
        t5600 = !(10.0_f32 > t5564);
        if t5600 {
        } else {
            t5601 = !(t5564 > -10.0_f32);
            if t5601 {
            } else {
                t5602 = !(8.300000190734863_f32 > t5572);
                if t5602 {
                } else {
                    t5603 = !(t5572 > 5.699999809265137_f32);
                    if t5603 {
                    } else {
                        t5604 = other.get(4);
                        t5605 = other.get(8);
                        t5606 = other.get(12);
                        plane(v, [t5604, t5605, t5606], [t5548, t5549, t5550], 0.5_f32);
                    }
                }
                t5607 = !(0.30000001192092896_f32 > t5574);
                if t5607 {
                } else {
                    t5608 = !(t5574 > -0.30000001192092896_f32);
                    if t5608 {
                    } else {
                        t5609 = (t5559 * 7.0_f32);
                        t5610 = (t5557 * 7.0_f32);
                        t5611 = (t5555 * 7.0_f32);
                        t5612 = other.get(4);
                        t5613 = (t5609 + t5612);
                        t5614 = other.get(8);
                        t5615 = (t5610 + t5614);
                        t5616 = other.get(12);
                        t5617 = (t5611 + t5616);
                        plane(v, [t5613, t5615, t5617], [t5559, t5557, t5555], 1.5_f32);
                    }
                }
                t5618 = (t5548 * 0.30000001192092896_f32);
                t5619 = (t5549 * 0.30000001192092896_f32);
                t5620 = (t5550 * 0.30000001192092896_f32);
                t5621 = (t5559 * 5.699999809265137_f32);
                t5622 = (t5557 * 5.699999809265137_f32);
                t5623 = (t5555 * 5.699999809265137_f32);
                t5624 = other.get(4);
                t5625 = (t5621 + t5624);
                t5626 = other.get(8);
                t5627 = (t5622 + t5626);
                t5628 = other.get(12);
                t5629 = (t5623 + t5628);
                t5630 = (t5618 + t5625);
                t5631 = (t5619 + t5627);
                t5632 = (t5620 + t5629);
                line(
                    v,
                    [t5630, t5631, t5632],
                    [t5532, t5533, t5534],
                    0.20000000298023224_f32,
                );
                t5633 = (t5548 * 0.30000001192092896_f32);
                t5634 = (t5549 * 0.30000001192092896_f32);
                t5635 = (t5550 * 0.30000001192092896_f32);
                t5636 = (t5559 * 8.300000190734863_f32);
                t5637 = (t5557 * 8.300000190734863_f32);
                t5638 = (t5555 * 8.300000190734863_f32);
                t5639 = other.get(4);
                t5640 = (t5636 + t5639);
                t5641 = other.get(8);
                t5642 = (t5637 + t5641);
                t5643 = other.get(12);
                t5644 = (t5638 + t5643);
                t5645 = (t5633 + t5640);
                t5646 = (t5634 + t5642);
                t5647 = (t5635 + t5644);
                line(
                    v,
                    [t5645, t5646, t5647],
                    [t5532, t5533, t5534],
                    0.20000000298023224_f32,
                );
                t5648 = (t5548 * 0.30000001192092896_f32);
                t5649 = (t5549 * 0.30000001192092896_f32);
                t5650 = (t5550 * 0.30000001192092896_f32);
                t5651 = (t5559 * 5.699999809265137_f32);
                t5652 = (t5557 * 5.699999809265137_f32);
                t5653 = (t5555 * 5.699999809265137_f32);
                t5654 = other.get(4);
                t5655 = (t5651 + t5654);
                t5656 = other.get(8);
                t5657 = (t5652 + t5656);
                t5658 = other.get(12);
                t5659 = (t5653 + t5658);
                t5660 = (t5655 - t5648);
                t5661 = (t5657 - t5649);
                t5662 = (t5659 - t5650);
                line(
                    v,
                    [t5660, t5661, t5662],
                    [t5532, t5533, t5534],
                    0.20000000298023224_f32,
                );
                t5663 = (t5548 * 0.30000001192092896_f32);
                t5664 = (t5549 * 0.30000001192092896_f32);
                t5665 = (t5550 * 0.30000001192092896_f32);
                t5666 = (t5559 * 8.300000190734863_f32);
                t5667 = (t5557 * 8.300000190734863_f32);
                t5668 = (t5555 * 8.300000190734863_f32);
                t5669 = other.get(4);
                t5670 = (t5666 + t5669);
                t5671 = other.get(8);
                t5672 = (t5667 + t5671);
                t5673 = other.get(12);
                t5674 = (t5668 + t5673);
                t5675 = (t5670 - t5663);
                t5676 = (t5672 - t5664);
                t5677 = (t5674 - t5665);
                line(
                    v,
                    [t5675, t5676, t5677],
                    [t5532, t5533, t5534],
                    0.20000000298023224_f32,
                );
            }
        }
        t5678 = !(-10.0_f32 > t5564);
        if t5678 {
        } else {
            t5679 = !(t5564 > -20.0_f32);
            if t5679 {
            } else {
                t5680 = (t5564 + 20.0_f32);
                t5681 = (t5680 * 0.550000011920929_f32);
                t5682 = (t5681 + 2.799999952316284_f32);
                t5683 = !(t5682 > t5572);
                if t5683 {
                } else {
                    t5684 = f64::from(t5681);
                    t5686 = f64::from(t5572);
                    t5688 = (t5684 + 0.2);
                    t5689 = !(t5686 > t5688);
                    if t5689 {
                    } else {
                        t5690 = other.get(4);
                        t5691 = other.get(8);
                        t5692 = other.get(12);
                        plane(v, [t5690, t5691, t5692], [t5548, t5549, t5550], 0.5_f32);
                    }
                }
                t5693 = !(0.30000001192092896_f32 > t5574);
                if t5693 {
                } else {
                    t5694 = !(t5574 > -0.30000001192092896_f32);
                    if t5694 {
                    } else {
                        t5695 = (t5532 * 0.550000011920929_f32);
                        t5696 = (t5533 * 0.550000011920929_f32);
                        t5697 = (t5534 * 0.550000011920929_f32);
                        t5698 = (t5559 - t5695);
                        t5699 = (t5557 - t5696);
                        t5700 = (t5555 - t5697);
                        t5701 = (t5559 * 2.75_f32);
                        t5702 = (t5557 * 2.75_f32);
                        t5703 = (t5555 * 2.75_f32);
                        t5704 = (t5532 * 20.0_f32);
                        t5705 = (t5533 * 20.0_f32);
                        t5706 = (t5534 * 20.0_f32);
                        t5707 = other.get(4);
                        t5708 = (t5707 - t5704);
                        t5709 = other.get(8);
                        t5710 = (t5709 - t5705);
                        t5711 = other.get(12);
                        t5712 = (t5711 - t5706);
                        t5713 = (t5701 + t5708);
                        t5714 = (t5702 + t5710);
                        t5715 = (t5703 + t5712);
                        plane(
                            v,
                            [t5713, t5714, t5715],
                            [t5698, t5699, t5700],
                            1.3140000104904175_f32,
                        );
                    }
                }
                t5716 = (t5559 * 0.550000011920929_f32);
                t5717 = (t5557 * 0.550000011920929_f32);
                t5718 = (t5555 * 0.550000011920929_f32);
                t5719 = (t5716 + t5532);
                t5720 = (t5717 + t5533);
                t5721 = (t5718 + t5534);
                t5722 = (t5559 * 2.799999952316284_f32);
                t5723 = (t5557 * 2.799999952316284_f32);
                t5724 = (t5555 * 2.799999952316284_f32);
                t5725 = (t5548 * 0.30000001192092896_f32);
                t5726 = (t5549 * 0.30000001192092896_f32);
                t5727 = (t5550 * 0.30000001192092896_f32);
                t5728 = (t5532 * 20.0_f32);
                t5729 = (t5533 * 20.0_f32);
                t5730 = (t5534 * 20.0_f32);
                t5731 = other.get(4);
                t5732 = (t5731 - t5728);
                t5733 = other.get(8);
                t5734 = (t5733 - t5729);
                t5735 = other.get(12);
                t5736 = (t5735 - t5730);
                t5737 = (t5725 + t5732);
                t5738 = (t5726 + t5734);
                t5739 = (t5727 + t5736);
                t5740 = (t5722 + t5737);
                t5741 = (t5723 + t5738);
                t5742 = (t5724 + t5739);
                line(
                    v,
                    [t5740, t5741, t5742],
                    [t5719, t5720, t5721],
                    0.20000000298023224_f32,
                );
                t5743 = (t5559 * 0.550000011920929_f32);
                t5744 = (t5557 * 0.550000011920929_f32);
                t5745 = (t5555 * 0.550000011920929_f32);
                t5746 = (t5743 + t5532);
                t5747 = (t5744 + t5533);
                t5748 = (t5745 + t5534);
                t5749 = (t5559 * 2.799999952316284_f32);
                t5750 = (t5557 * 2.799999952316284_f32);
                t5751 = (t5555 * 2.799999952316284_f32);
                t5752 = (t5548 * 0.30000001192092896_f32);
                t5753 = (t5549 * 0.30000001192092896_f32);
                t5754 = (t5550 * 0.30000001192092896_f32);
                t5755 = (t5532 * 20.0_f32);
                t5756 = (t5533 * 20.0_f32);
                t5757 = (t5534 * 20.0_f32);
                t5758 = other.get(4);
                t5759 = (t5758 - t5755);
                t5760 = other.get(8);
                t5761 = (t5760 - t5756);
                t5762 = other.get(12);
                t5763 = (t5762 - t5757);
                t5764 = (t5759 - t5752);
                t5765 = (t5761 - t5753);
                t5766 = (t5763 - t5754);
                t5767 = (t5749 + t5764);
                t5768 = (t5750 + t5765);
                t5769 = (t5751 + t5766);
                line(
                    v,
                    [t5767, t5768, t5769],
                    [t5746, t5747, t5748],
                    0.20000000298023224_f32,
                );
                t5770 = (t5559 * 0.550000011920929_f32);
                t5771 = (t5557 * 0.550000011920929_f32);
                t5772 = (t5555 * 0.550000011920929_f32);
                t5773 = (t5770 + t5532);
                t5774 = (t5771 + t5533);
                t5775 = (t5772 + t5534);
                t5776 = (t5559 * 0.20000000298023224_f32);
                t5777 = (t5557 * 0.20000000298023224_f32);
                t5778 = (t5555 * 0.20000000298023224_f32);
                t5779 = (t5548 * 0.30000001192092896_f32);
                t5780 = (t5549 * 0.30000001192092896_f32);
                t5781 = (t5550 * 0.30000001192092896_f32);
                t5782 = (t5532 * 20.0_f32);
                t5783 = (t5533 * 20.0_f32);
                t5784 = (t5534 * 20.0_f32);
                t5785 = other.get(4);
                t5786 = (t5785 - t5782);
                t5787 = other.get(8);
                t5788 = (t5787 - t5783);
                t5789 = other.get(12);
                t5790 = (t5789 - t5784);
                t5791 = (t5779 + t5786);
                t5792 = (t5780 + t5788);
                t5793 = (t5781 + t5790);
                t5794 = (t5776 + t5791);
                t5795 = (t5777 + t5792);
                t5796 = (t5778 + t5793);
                line(
                    v,
                    [t5794, t5795, t5796],
                    [t5773, t5774, t5775],
                    0.20000000298023224_f32,
                );
                t5797 = (t5559 * 0.550000011920929_f32);
                t5798 = (t5557 * 0.550000011920929_f32);
                t5799 = (t5555 * 0.550000011920929_f32);
                t5800 = (t5797 + t5532);
                t5801 = (t5798 + t5533);
                t5802 = (t5799 + t5534);
                t5803 = (t5559 * 0.20000000298023224_f32);
                t5804 = (t5557 * 0.20000000298023224_f32);
                t5805 = (t5555 * 0.20000000298023224_f32);
                t5806 = (t5548 * 0.30000001192092896_f32);
                t5807 = (t5549 * 0.30000001192092896_f32);
                t5808 = (t5550 * 0.30000001192092896_f32);
                t5809 = (t5532 * 20.0_f32);
                t5810 = (t5533 * 20.0_f32);
                t5811 = (t5534 * 20.0_f32);
                t5812 = other.get(4);
                t5813 = (t5812 - t5809);
                t5814 = other.get(8);
                t5815 = (t5814 - t5810);
                t5816 = other.get(12);
                t5817 = (t5816 - t5811);
                t5818 = (t5813 - t5806);
                t5819 = (t5815 - t5807);
                t5820 = (t5817 - t5808);
                t5821 = (t5803 + t5818);
                t5822 = (t5804 + t5819);
                t5823 = (t5805 + t5820);
                line(
                    v,
                    [t5821, t5822, t5823],
                    [t5800, t5801, t5802],
                    0.20000000298023224_f32,
                );
            }
        }
        t5824 = !(20.0_f32 > t5564);
        if t5824 {
        } else {
            t5825 = !(t5564 > 10.0_f32);
            if t5825 {
            } else {
                t5826 = (20.0_f32 - t5564);
                t5827 = (t5826 * 0.550000011920929_f32);
                t5828 = (t5827 + 2.799999952316284_f32);
                t5829 = !(t5828 > t5572);
                if t5829 {
                } else {
                    t5830 = (t5827 + 0.20000000298023224_f32);
                    t5831 = !(t5572 > t5830);
                    if t5831 {
                    } else {
                        t5832 = other.get(4);
                        t5833 = other.get(8);
                        t5834 = other.get(12);
                        plane(v, [t5832, t5833, t5834], [t5548, t5549, t5550], 0.5_f32);
                    }
                }
                t5835 = f64::from(t5574);
                t5837 = !(0.3 > t5835);
                if t5837 {
                } else {
                    t5838 = f64::from(t5574);
                    t5840 = !(t5838 > -(0.3));
                    if t5840 {
                    } else {
                        t5841 = (t5532 * 0.550000011920929_f32);
                        t5842 = (t5533 * 0.550000011920929_f32);
                        t5843 = (t5534 * 0.550000011920929_f32);
                        t5844 = (t5841 + t5559);
                        t5845 = (t5842 + t5557);
                        t5846 = (t5843 + t5555);
                        t5847 = (t5559 * 2.75_f32);
                        t5848 = (t5557 * 2.75_f32);
                        t5849 = (t5555 * 2.75_f32);
                        t5850 = (t5532 * 20.0_f32);
                        t5851 = (t5533 * 20.0_f32);
                        t5852 = (t5534 * 20.0_f32);
                        t5853 = other.get(4);
                        t5854 = (t5850 + t5853);
                        t5855 = other.get(8);
                        t5856 = (t5851 + t5855);
                        t5857 = other.get(12);
                        t5858 = (t5852 + t5857);
                        t5859 = (t5847 + t5854);
                        t5860 = (t5848 + t5856);
                        t5861 = (t5849 + t5858);
                        plane(
                            v,
                            [t5859, t5860, t5861],
                            [t5844, t5845, t5846],
                            1.3140000104904175_f32,
                        );
                    }
                }
                t5862 = (t5559 * 0.550000011920929_f32);
                t5863 = (t5557 * 0.550000011920929_f32);
                t5864 = (t5555 * 0.550000011920929_f32);
                t5865 = (t5532 - t5862);
                t5866 = (t5533 - t5863);
                t5867 = (t5534 - t5864);
                t5868 = (t5559 * 2.799999952316284_f32);
                t5869 = (t5557 * 2.799999952316284_f32);
                t5870 = (t5555 * 2.799999952316284_f32);
                t5871 = (t5548 * 0.30000001192092896_f32);
                t5872 = (t5549 * 0.30000001192092896_f32);
                t5873 = (t5550 * 0.30000001192092896_f32);
                t5874 = (t5532 * 20.0_f32);
                t5875 = (t5533 * 20.0_f32);
                t5876 = (t5534 * 20.0_f32);
                t5877 = other.get(4);
                t5878 = (t5874 + t5877);
                t5879 = other.get(8);
                t5880 = (t5875 + t5879);
                t5881 = other.get(12);
                t5882 = (t5876 + t5881);
                t5883 = (t5871 + t5878);
                t5884 = (t5872 + t5880);
                t5885 = (t5873 + t5882);
                t5886 = (t5868 + t5883);
                t5887 = (t5869 + t5884);
                t5888 = (t5870 + t5885);
                line(
                    v,
                    [t5886, t5887, t5888],
                    [t5865, t5866, t5867],
                    0.20000000298023224_f32,
                );
                t5889 = (t5559 * 0.550000011920929_f32);
                t5890 = (t5557 * 0.550000011920929_f32);
                t5891 = (t5555 * 0.550000011920929_f32);
                t5892 = (t5532 - t5889);
                t5893 = (t5533 - t5890);
                t5894 = (t5534 - t5891);
                t5895 = (t5559 * 2.799999952316284_f32);
                t5896 = (t5557 * 2.799999952316284_f32);
                t5897 = (t5555 * 2.799999952316284_f32);
                t5898 = (t5548 * 0.30000001192092896_f32);
                t5899 = (t5549 * 0.30000001192092896_f32);
                t5900 = (t5550 * 0.30000001192092896_f32);
                t5901 = (t5532 * 20.0_f32);
                t5902 = (t5533 * 20.0_f32);
                t5903 = (t5534 * 20.0_f32);
                t5904 = other.get(4);
                t5905 = (t5901 + t5904);
                t5906 = other.get(8);
                t5907 = (t5902 + t5906);
                t5908 = other.get(12);
                t5909 = (t5903 + t5908);
                t5910 = (t5905 - t5898);
                t5911 = (t5907 - t5899);
                t5912 = (t5909 - t5900);
                t5913 = (t5895 + t5910);
                t5914 = (t5896 + t5911);
                t5915 = (t5897 + t5912);
                line(
                    v,
                    [t5913, t5914, t5915],
                    [t5892, t5893, t5894],
                    0.20000000298023224_f32,
                );
                t5916 = (t5559 * 0.550000011920929_f32);
                t5917 = (t5557 * 0.550000011920929_f32);
                t5918 = (t5555 * 0.550000011920929_f32);
                t5919 = (t5916 + t5532);
                t5920 = (t5917 + t5533);
                t5921 = (t5918 + t5534);
                t5922 = (t5559 * 0.20000000298023224_f32);
                t5923 = (t5557 * 0.20000000298023224_f32);
                t5924 = (t5555 * 0.20000000298023224_f32);
                t5925 = (t5548 * 0.30000001192092896_f32);
                t5926 = (t5549 * 0.30000001192092896_f32);
                t5927 = (t5550 * 0.30000001192092896_f32);
                t5928 = (t5532 * 20.0_f32);
                t5929 = (t5533 * 20.0_f32);
                t5930 = (t5534 * 20.0_f32);
                t5931 = other.get(4);
                t5932 = (t5931 - t5928);
                t5933 = other.get(8);
                t5934 = (t5933 - t5929);
                t5935 = other.get(12);
                t5936 = (t5935 - t5930);
                t5937 = (t5925 + t5932);
                t5938 = (t5926 + t5934);
                t5939 = (t5927 + t5936);
                t5940 = (t5922 + t5937);
                t5941 = (t5923 + t5938);
                t5942 = (t5924 + t5939);
                line(
                    v,
                    [t5940, t5941, t5942],
                    [t5919, t5920, t5921],
                    0.20000000298023224_f32,
                );
                t5943 = (t5559 * 0.550000011920929_f32);
                t5944 = (t5557 * 0.550000011920929_f32);
                t5945 = (t5555 * 0.550000011920929_f32);
                t5946 = (t5943 + t5532);
                t5947 = (t5944 + t5533);
                t5948 = (t5945 + t5534);
                t5949 = (t5559 * 0.20000000298023224_f32);
                t5950 = (t5557 * 0.20000000298023224_f32);
                t5951 = (t5555 * 0.20000000298023224_f32);
                t5952 = (t5548 * 0.30000001192092896_f32);
                t5953 = (t5549 * 0.30000001192092896_f32);
                t5954 = (t5550 * 0.30000001192092896_f32);
                t5955 = (t5532 * 20.0_f32);
                t5956 = (t5533 * 20.0_f32);
                t5957 = (t5534 * 20.0_f32);
                t5958 = other.get(4);
                t5959 = (t5958 - t5955);
                t5960 = other.get(8);
                t5961 = (t5960 - t5956);
                t5962 = other.get(12);
                t5963 = (t5962 - t5957);
                t5964 = (t5959 - t5952);
                t5965 = (t5961 - t5953);
                t5966 = (t5963 - t5954);
                t5967 = (t5949 + t5964);
                t5968 = (t5950 + t5965);
                t5969 = (t5951 + t5966);
                line(
                    v,
                    [t5967, t5968, t5969],
                    [t5946, t5947, t5948],
                    0.20000000298023224_f32,
                );
            }
        }
        t5970 = !(3.0_f32 > t5572);
        if t5970 {
        } else {
            t5971 = other.get(16);
            t5972 = (t5971 * 20.0_f32);
            t5973 = other.get(20);
            t5974 = (t5973 * 20.0_f32);
            t5975 = other.get(24);
            t5976 = (t5975 * 20.0_f32);
            t5977 = other.get(4);
            t5978 = (t5977 - t5972);
            t5979 = other.get(8);
            t5980 = (t5979 - t5974);
            t5981 = other.get(12);
            t5982 = (t5981 - t5976);
            line(v, [t5978, t5980, t5982], [t5559, t5557, t5555], 0.5_f32);
            t5983 = other.get(16);
            t5984 = (t5983 * 20.0_f32);
            t5985 = other.get(20);
            t5986 = (t5985 * 20.0_f32);
            t5987 = other.get(24);
            t5988 = (t5987 * 20.0_f32);
            t5989 = other.get(4);
            t5990 = (t5984 + t5989);
            t5991 = other.get(8);
            t5992 = (t5986 + t5991);
            t5993 = other.get(12);
            t5994 = (t5988 + t5993);
            line(v, [t5990, t5992, t5994], [t5559, t5557, t5555], 0.5_f32);
        }
    }
}
fn kind_31(v: &mut ObjectRecord, other: &mut ObjectRecord, scratch: &mut V3) {
    let mut t5998: f32 = 0.0;
    let mut t5999: f32 = 0.0;
    let mut t6000: f32 = 0.0;
    let mut t6001: f32 = 0.0;
    let mut t6002: f32 = 0.0;
    let mut t6003: f32 = 0.0;
    let mut t6004: f32 = 0.0;
    let mut t6005: f32 = 0.0;
    let mut t6006: f32 = 0.0;
    let mut t6007: bool = false;
    let mut t6008: f32 = 0.0;
    let mut t6009: f32 = 0.0;
    let mut t6010: f32 = 0.0;
    let mut t6011: f32 = 0.0;
    let mut t6012: f32 = 0.0;
    let mut t6013: f32 = 0.0;
    let mut t6014: f32 = 0.0;
    let mut t6015: f32 = 0.0;
    let mut t6016: f32 = 0.0;
    let mut t6017: f32 = 0.0;
    let mut t6018: f32 = 0.0;
    let mut t6019: f32 = 0.0;
    let mut t6020: f32 = 0.0;
    let mut t6021: f32 = 0.0;
    let mut t6022: f32 = 0.0;
    let mut t6023: f32 = 0.0;
    let mut t6024: f32 = 0.0;
    let mut t6025: f32 = 0.0;
    let mut t6026: f32 = 0.0;
    let mut t6027: f32 = 0.0;
    let mut t6028: f32 = 0.0;
    let mut t6029: f32 = 0.0;
    let mut t6030: f32 = 0.0;
    let mut t6031: f32 = 0.0;
    let mut t6032: f32 = 0.0;
    let mut t6033: f32 = 0.0;
    let mut t6034: f32 = 0.0;
    let mut t6035: f32 = 0.0;
    let mut t6036: f32 = 0.0;
    let mut t6037: f32 = 0.0;
    let mut t6038: f32 = 0.0;
    let mut t6039: f32 = 0.0;
    let mut t6040: f32 = 0.0;
    let mut t6041: bool = false;
    let mut t6055: f32 = 0.0;
    let mut t6056: f32 = 0.0;
    let mut t6057: f32 = 0.0;
    let mut t6058: f32 = 0.0;
    let mut t6059: f32 = 0.0;
    let mut t6060: f32 = 0.0;
    let mut t6061: f32 = 0.0;
    let mut t6062: f32 = 0.0;
    let mut t6063: f32 = 0.0;
    let mut t6064: f32 = 0.0;
    let mut t6065: f32 = 0.0;
    let mut t6066: f32 = 0.0;
    let mut t6067: f32 = 0.0;
    let mut t6068: f32 = 0.0;
    let mut t6069: f32 = 0.0;
    let mut t6070: f32 = 0.0;
    let mut t6071: f32 = 0.0;
    let mut t6072: f32 = 0.0;
    let mut t6073: f32 = 0.0;
    let mut t6074: f32 = 0.0;
    let mut t6075: f32 = 0.0;
    let mut t6076: f32 = 0.0;
    let mut t6077: f32 = 0.0;
    let mut t6078: f32 = 0.0;
    let mut t6079: f32 = 0.0;
    let mut t6080: f32 = 0.0;
    let mut t6081: f32 = 0.0;
    let mut t6082: f32 = 0.0;
    let mut t6083: f32 = 0.0;
    let mut t6084: f32 = 0.0;
    let mut t6085: f32 = 0.0;
    let mut t6086: f32 = 0.0;
    let mut t6087: f32 = 0.0;
    let mut t6089: f32 = 0.0;
    let mut t6090: f32 = 0.0;
    let mut t6091: f32 = 0.0;
    let mut t6092: f32 = 0.0;
    let mut t6093: f32 = 0.0;
    let mut t6094: f32 = 0.0;
    let mut t6095: f32 = 0.0;
    let mut t6096: f32 = 0.0;
    let mut t6097: f32 = 0.0;
    let mut t6098: f32 = 0.0;
    let mut t6099: f32 = 0.0;
    let mut t6100: f32 = 0.0;
    let mut t6101: f32 = 0.0;
    let mut t6102: f32 = 0.0;
    let mut t6103: f32 = 0.0;
    let mut t6042: bool = false;
    let mut t6043: f32 = 0.0;
    let mut t6044: f32 = 0.0;
    let mut t6045: f32 = 0.0;
    let mut t6046: f32 = 0.0;
    let mut t6047: f32 = 0.0;
    let mut t6048: f32 = 0.0;
    let mut t6049: f32 = 0.0;
    let mut t6050: f32 = 0.0;
    let mut t6051: f32 = 0.0;
    let mut t6052: f32 = 0.0;
    let mut t6053: f32 = 0.0;
    let mut t6054: f32 = 0.0;
    t5998 = (v.vec(4)[0] - other.vec(4)[0]);
    t5999 = (v.vec(4)[1] - other.vec(4)[1]);
    t6000 = (v.vec(4)[2] - other.vec(4)[2]);
    t6001 = v.get(48);
    t6002 = (t6001 + 3.0_f32);
    t6003 = (t5998 * t5998);
    t6004 = (t6000 * t6000);
    t6005 = (t6002 * t6002);
    t6006 = (t6003 + t6004);
    t6007 = !(t6005 > t6006);
    if t6007 {
    } else {
        t6008 = other.get(16);
        t6009 = other.get(20);
        t6010 = other.get(24);
        scratch[0] = t6008;
        scratch[1] = t6009;
        scratch[2] = t6010;
        t6011 = (t6009 * 0.0_f32);
        t6012 = (t6008 * 0.0_f32);
        t6013 = (t6010 * 0.0_f32);
        t6014 = (t6010 - t6011);
        t6015 = (t6011 - t6008);
        t6016 = (t6012 - t6013);
        t6017 = (t6014 * t6014);
        t6018 = (t6016 * t6016);
        t6019 = (t6018 + t6017);
        t6020 = (t6015 * t6015);
        t6021 = (t6019 + t6020);
        t6022 = sqrt(t6021);
        t6023 = (t6022 + 0.0010000000474974513_f32);
        t6024 = (t6014 / t6023);
        t6025 = (t6016 / t6023);
        t6026 = (t6015 / t6023);
        t6027 = (t6024 * t6009);
        t6028 = (t6025 * t6008);
        t6029 = (t6024 * t6010);
        t6030 = (t6028 - t6027);
        t6031 = (t6025 * t6010);
        t6032 = (t6026 * t6009);
        t6033 = (t6026 * t6008);
        t6034 = (t6032 - t6031);
        t6035 = (t6029 - t6033);
        t6036 = (t5999 * t6009);
        t6037 = (t5998 * t6008);
        t6038 = (t6000 * t6010);
        t6039 = (t6037 + t6036);
        t6040 = (t6039 + t6038);
        t6041 = !(t6040 > -2.5999999046325684_f32);
        if t6041 {
        } else {
            t6042 = !(2.5999999046325684_f32 > t6040);
            if t6042 {
            } else {
                t6043 = other.get(4);
                t6044 = other.get(8);
                t6045 = other.get(12);
                plane(
                    v,
                    [t6043, t6044, t6045],
                    [t6024, t6025, t6026],
                    0.4000000059604645_f32,
                );
                t6046 = (t6034 * 0.800000011920929_f32);
                t6047 = (t6035 * 0.800000011920929_f32);
                t6048 = (t6030 * 0.800000011920929_f32);
                t6049 = other.get(4);
                t6050 = (t6046 + t6049);
                t6051 = other.get(8);
                t6052 = (t6047 + t6051);
                t6053 = other.get(12);
                t6054 = (t6048 + t6053);
                line(
                    v,
                    [t6050, t6052, t6054],
                    [t6008, t6009, t6010],
                    0.4000000059604645_f32,
                );
            }
        }
        t6055 = (t6008 * 2.5999999046325684_f32);
        t6056 = (t6009 * 2.5999999046325684_f32);
        t6057 = (t6010 * 2.5999999046325684_f32);
        t6058 = other.get(4);
        t6059 = (t6055 + t6058);
        t6060 = other.get(8);
        t6061 = (t6056 + t6060);
        t6062 = other.get(12);
        t6063 = (t6057 + t6062);
        line(
            v,
            [t6059, t6061, t6063],
            [t6034, t6035, t6030],
            0.4000000059604645_f32,
        );
        t6064 = (t6008 * 2.5999999046325684_f32);
        t6065 = (t6009 * 2.5999999046325684_f32);
        t6066 = (t6010 * 2.5999999046325684_f32);
        t6067 = other.get(4);
        t6068 = (t6067 - t6064);
        t6069 = other.get(8);
        t6070 = (t6069 - t6065);
        t6071 = other.get(12);
        t6072 = (t6071 - t6066);
        line(
            v,
            [t6068, t6070, t6072],
            [t6034, t6035, t6030],
            0.4000000059604645_f32,
        );
        t6073 = (t6008 * 2.5999999046325684_f32);
        t6074 = (t6009 * 2.5999999046325684_f32);
        t6075 = (t6010 * 2.5999999046325684_f32);
        t6076 = (t6034 * 0.800000011920929_f32);
        t6077 = (t6035 * 0.800000011920929_f32);
        t6078 = (t6030 * 0.800000011920929_f32);
        t6079 = other.get(4);
        t6080 = (t6076 + t6079);
        t6081 = other.get(8);
        t6082 = (t6077 + t6081);
        t6083 = other.get(12);
        t6084 = (t6078 + t6083);
        t6085 = (t6073 + t6080);
        t6086 = (t6074 + t6082);
        t6087 = (t6075 + t6084);
        point(v, [t6085, t6086, t6087], 0.4000000059604645_f32, 1.0_f32);
        t6089 = (t6008 * 2.5999999046325684_f32);
        t6090 = (t6009 * 2.5999999046325684_f32);
        t6091 = (t6010 * 2.5999999046325684_f32);
        t6092 = (t6034 * 0.800000011920929_f32);
        t6093 = (t6035 * 0.800000011920929_f32);
        t6094 = (t6030 * 0.800000011920929_f32);
        t6095 = other.get(4);
        t6096 = (t6092 + t6095);
        t6097 = other.get(8);
        t6098 = (t6093 + t6097);
        t6099 = other.get(12);
        t6100 = (t6094 + t6099);
        t6101 = (t6096 - t6089);
        t6102 = (t6098 - t6090);
        t6103 = (t6100 - t6091);
        point(v, [t6101, t6102, t6103], 0.4000000059604645_f32, 1.0_f32);
    }
}
fn kind_34(v: &mut ObjectRecord, other: &mut ObjectRecord, scratch: &mut V3) {
    let mut t6108: f32 = 0.0;
    let mut t6109: f32 = 0.0;
    let mut t6110: f32 = 0.0;
    let mut t6111: f32 = 0.0;
    let mut t6112: f32 = 0.0;
    let mut t6113: f32 = 0.0;
    let mut t6114: f32 = 0.0;
    let mut t6115: f32 = 0.0;
    let mut t6116: f32 = 0.0;
    let mut t6117: bool = false;
    let mut t6118: f32 = 0.0;
    let mut t6119: f32 = 0.0;
    let mut t6120: f32 = 0.0;
    let mut t6121: f32 = 0.0;
    let mut t6122: f32 = 0.0;
    let mut t6123: f32 = 0.0;
    let mut t6124: f32 = 0.0;
    let mut t6125: f32 = 0.0;
    let mut t6126: f32 = 0.0;
    let mut t6127: f32 = 0.0;
    let mut t6128: f32 = 0.0;
    let mut t6129: f32 = 0.0;
    let mut t6130: f32 = 0.0;
    let mut t6131: f32 = 0.0;
    let mut t6132: f32 = 0.0;
    let mut t6133: f32 = 0.0;
    let mut t6134: f32 = 0.0;
    let mut t6135: f32 = 0.0;
    let mut t6136: f32 = 0.0;
    let mut t6137: f32 = 0.0;
    let mut t6138: f32 = 0.0;
    let mut t6139: f32 = 0.0;
    let mut t6140: f32 = 0.0;
    let mut t6141: f32 = 0.0;
    let mut t6142: f32 = 0.0;
    let mut t6143: f32 = 0.0;
    let mut t6144: f32 = 0.0;
    let mut t6145: f32 = 0.0;
    let mut t6146: f32 = 0.0;
    let mut t6147: f32 = 0.0;
    let mut t6148: f32 = 0.0;
    let mut t6149: f32 = 0.0;
    let mut t6150: f32 = 0.0;
    let mut t6151: f32 = 0.0;
    let mut t6152: f32 = 0.0;
    let mut t6153: f32 = 0.0;
    let mut t6154: f32 = 0.0;
    let mut t6155: f32 = 0.0;
    let mut t6156: bool = false;
    let mut t6190: bool = false;
    let mut t6237: f32 = 0.0;
    let mut t6238: f32 = 0.0;
    let mut t6239: f32 = 0.0;
    let mut t6240: f32 = 0.0;
    let mut t6241: f32 = 0.0;
    let mut t6242: f32 = 0.0;
    let mut t6243: f32 = 0.0;
    let mut t6244: f32 = 0.0;
    let mut t6245: f32 = 0.0;
    let mut t6246: f32 = 0.0;
    let mut t6247: f32 = 0.0;
    let mut t6248: f32 = 0.0;
    let mut t6249: f32 = 0.0;
    let mut t6250: f32 = 0.0;
    let mut t6251: f32 = 0.0;
    let mut t6252: f32 = 0.0;
    let mut t6253: f32 = 0.0;
    let mut t6254: f32 = 0.0;
    let mut t6255: f32 = 0.0;
    let mut t6256: f32 = 0.0;
    let mut t6257: f32 = 0.0;
    let mut t6259: f32 = 0.0;
    let mut t6260: f32 = 0.0;
    let mut t6261: f32 = 0.0;
    let mut t6262: f32 = 0.0;
    let mut t6263: f32 = 0.0;
    let mut t6264: f32 = 0.0;
    let mut t6265: f32 = 0.0;
    let mut t6266: f32 = 0.0;
    let mut t6267: f32 = 0.0;
    let mut t6268: f32 = 0.0;
    let mut t6269: f32 = 0.0;
    let mut t6270: f32 = 0.0;
    let mut t6272: f32 = 0.0;
    let mut t6273: f32 = 0.0;
    let mut t6274: f32 = 0.0;
    let mut t6275: f32 = 0.0;
    let mut t6276: f32 = 0.0;
    let mut t6277: f32 = 0.0;
    let mut t6278: f32 = 0.0;
    let mut t6279: f32 = 0.0;
    let mut t6280: f32 = 0.0;
    let mut t6281: f32 = 0.0;
    let mut t6282: f32 = 0.0;
    let mut t6283: f32 = 0.0;
    let mut t6285: f32 = 0.0;
    let mut t6286: f32 = 0.0;
    let mut t6287: f32 = 0.0;
    let mut t6288: f32 = 0.0;
    let mut t6289: f32 = 0.0;
    let mut t6290: f32 = 0.0;
    let mut t6291: f32 = 0.0;
    let mut t6292: f32 = 0.0;
    let mut t6293: f32 = 0.0;
    let mut t6294: f32 = 0.0;
    let mut t6295: f32 = 0.0;
    let mut t6296: f32 = 0.0;
    let mut t6157: bool = false;
    let mut t6191: f32 = 0.0;
    let mut t6192: f32 = 0.0;
    let mut t6193: f32 = 0.0;
    let mut t6194: f32 = 0.0;
    let mut t6195: f32 = 0.0;
    let mut t6196: f32 = 0.0;
    let mut t6197: f32 = 0.0;
    let mut t6198: f32 = 0.0;
    let mut t6199: f32 = 0.0;
    let mut t6200: f32 = 0.0;
    let mut t6201: f32 = 0.0;
    let mut t6202: f32 = 0.0;
    let mut t6203: f32 = 0.0;
    let mut t6204: f32 = 0.0;
    let mut t6205: f32 = 0.0;
    let mut t6206: f32 = 0.0;
    let mut t6207: f32 = 0.0;
    let mut t6208: f32 = 0.0;
    let mut t6209: f32 = 0.0;
    let mut t6210: f32 = 0.0;
    let mut t6211: f32 = 0.0;
    let mut t6212: f32 = 0.0;
    let mut t6213: f32 = 0.0;
    let mut t6214: f32 = 0.0;
    let mut t6215: f32 = 0.0;
    let mut t6216: f32 = 0.0;
    let mut t6217: f32 = 0.0;
    let mut t6218: f32 = 0.0;
    let mut t6219: f32 = 0.0;
    let mut t6220: f32 = 0.0;
    let mut t6221: f32 = 0.0;
    let mut t6222: f32 = 0.0;
    let mut t6223: f32 = 0.0;
    let mut t6224: f32 = 0.0;
    let mut t6225: f32 = 0.0;
    let mut t6226: f32 = 0.0;
    let mut t6227: f32 = 0.0;
    let mut t6228: f32 = 0.0;
    let mut t6229: f32 = 0.0;
    let mut t6230: f32 = 0.0;
    let mut t6231: f32 = 0.0;
    let mut t6232: f32 = 0.0;
    let mut t6158: bool = false;
    let mut t6162: f32 = 0.0;
    let mut t6163: f32 = 0.0;
    let mut t6164: f32 = 0.0;
    let mut t6165: f32 = 0.0;
    let mut t6166: f32 = 0.0;
    let mut t6167: f32 = 0.0;
    let mut t6168: f32 = 0.0;
    let mut t6169: f32 = 0.0;
    let mut t6170: f32 = 0.0;
    let mut t6171: f32 = 0.0;
    let mut t6172: f32 = 0.0;
    let mut t6173: f32 = 0.0;
    let mut t6174: f32 = 0.0;
    let mut t6175: f32 = 0.0;
    let mut t6176: f32 = 0.0;
    let mut t6177: f32 = 0.0;
    let mut t6178: f32 = 0.0;
    let mut t6179: f32 = 0.0;
    let mut t6180: f32 = 0.0;
    let mut t6181: f32 = 0.0;
    let mut t6182: f32 = 0.0;
    let mut t6183: f32 = 0.0;
    let mut t6184: f32 = 0.0;
    let mut t6185: f32 = 0.0;
    let mut t6159: f32 = 0.0;
    let mut t6160: f32 = 0.0;
    let mut t6161: f32 = 0.0;
    t6108 = (v.vec(4)[0] - other.vec(4)[0]);
    t6109 = (v.vec(4)[1] - other.vec(4)[1]);
    t6110 = (v.vec(4)[2] - other.vec(4)[2]);
    t6111 = v.get(48);
    t6112 = (t6111 + 2.0_f32);
    t6113 = (t6108 * t6108);
    t6114 = (t6110 * t6110);
    t6115 = (t6112 * t6112);
    t6116 = (t6113 + t6114);
    t6117 = !(t6115 > t6116);
    if t6117 {
    } else {
        t6118 = other.get(16);
        t6119 = other.get(20);
        t6120 = other.get(24);
        scratch[0] = t6118;
        scratch[1] = t6119;
        t6121 = (t6119 * 0.0_f32);
        scratch[2] = t6120;
        t6122 = (t6118 * 0.0_f32);
        t6123 = (t6121 - t6118);
        t6124 = (t6120 - t6121);
        t6125 = (t6120 * 0.0_f32);
        t6126 = (t6122 - t6125);
        t6127 = (t6123 * t6123);
        t6128 = (t6124 * t6124);
        t6129 = (t6126 * t6126);
        t6130 = (t6128 + t6129);
        t6131 = (t6130 + t6127);
        t6132 = sqrt(t6131);
        t6133 = (t6132 + 0.0010000000474974513_f32);
        t6134 = (t6126 / t6133);
        t6135 = (t6124 / t6133);
        t6136 = (t6123 / t6133);
        t6137 = (t6134 * t6118);
        t6138 = (t6135 * t6119);
        t6139 = (t6135 * t6120);
        t6140 = (t6137 - t6138);
        t6141 = (t6136 * t6119);
        t6142 = (t6136 * t6118);
        t6143 = (t6139 - t6142);
        t6144 = (t6134 * t6120);
        t6145 = (t6108 * t6118);
        t6146 = (t6141 - t6144);
        t6147 = (t6109 * t6119);
        t6148 = (t6109 * t6143);
        t6149 = (t6145 + t6147);
        t6150 = (t6108 * t6146);
        t6151 = (t6150 + t6148);
        t6152 = (t6110 * t6120);
        t6153 = (t6110 * t6140);
        t6154 = (t6149 + t6152);
        t6155 = (t6151 + t6153);
        t6156 = !(t6154 > -1.600000023841858_f32);
        if t6156 {
        } else {
            t6157 = !(1.600000023841858_f32 > t6154);
            if t6157 {
            } else {
                t6158 = !(1.100000023841858_f32 > t6155);
                if t6158 {
                } else {
                    t6159 = other.get(4);
                    t6160 = other.get(8);
                    t6161 = other.get(12);
                    plane(
                        v,
                        [t6159, t6160, t6161],
                        [t6135, t6134, t6136],
                        0.800000011920929_f32,
                    );
                }
                t6162 = (t6135 * 0.4000000059604645_f32);
                t6163 = (t6134 * 0.4000000059604645_f32);
                t6164 = (t6146 * 0.800000011920929_f32);
                t6165 = (t6136 * 0.4000000059604645_f32);
                t6166 = (t6143 * 0.800000011920929_f32);
                t6167 = (t6140 * 0.800000011920929_f32);
                t6168 = other.get(4);
                t6169 = (t6164 + t6168);
                t6170 = other.get(8);
                t6171 = (t6170 + t6166);
                t6172 = other.get(12);
                t6173 = (t6172 + t6167);
                t6174 = (t6169 + t6162);
                t6175 = (t6171 + t6163);
                t6176 = (t6173 + t6165);
                line(
                    v,
                    [t6174, t6175, t6176],
                    [t6118, t6119, t6120],
                    0.4000000059604645_f32,
                );
                t6177 = other.get(8);
                t6178 = other.get(4);
                t6179 = (t6164 + t6178);
                t6180 = other.get(12);
                t6181 = (t6177 + t6166);
                t6182 = (t6180 + t6167);
                t6183 = (t6179 - t6162);
                t6184 = (t6181 - t6163);
                t6185 = (t6182 - t6165);
                line(
                    v,
                    [t6183, t6184, t6185],
                    [t6118, t6119, t6120],
                    0.4000000059604645_f32,
                );
            }
        }
        t6190 = !(1.100000023841858_f32 > t6155);
        if t6190 {
        } else {
            t6191 = (t6118 * 1.600000023841858_f32);
            t6192 = (t6135 * 0.4000000059604645_f32);
            t6193 = (t6134 * 0.4000000059604645_f32);
            t6194 = (t6136 * 0.4000000059604645_f32);
            t6195 = (t6119 * 1.600000023841858_f32);
            t6196 = (t6120 * 1.600000023841858_f32);
            t6197 = other.get(4);
            t6198 = (t6191 + t6197);
            t6199 = other.get(8);
            t6200 = (t6199 + t6195);
            t6201 = other.get(12);
            t6202 = (t6201 + t6196);
            t6203 = (t6198 + t6192);
            t6204 = (t6200 + t6193);
            t6205 = (t6202 + t6194);
            line(
                v,
                [t6203, t6204, t6205],
                [t6146, t6143, t6140],
                0.4000000059604645_f32,
            );
            t6206 = other.get(4);
            t6207 = other.get(8);
            t6208 = other.get(12);
            t6209 = (t6206 - t6191);
            t6210 = (t6207 - t6195);
            t6211 = (t6208 - t6196);
            t6212 = (t6209 + t6192);
            t6213 = (t6210 + t6193);
            t6214 = (t6211 + t6194);
            line(
                v,
                [t6212, t6213, t6214],
                [t6146, t6143, t6140],
                0.4000000059604645_f32,
            );
            t6215 = other.get(8);
            t6216 = other.get(12);
            t6217 = other.get(4);
            t6218 = (t6191 + t6217);
            t6219 = (t6215 + t6195);
            t6220 = (t6216 + t6196);
            t6221 = (t6218 - t6192);
            t6222 = (t6219 - t6193);
            t6223 = (t6220 - t6194);
            line(
                v,
                [t6221, t6222, t6223],
                [t6146, t6143, t6140],
                0.4000000059604645_f32,
            );
            t6224 = other.get(4);
            t6225 = other.get(8);
            t6226 = other.get(12);
            t6227 = (t6224 - t6191);
            t6228 = (t6225 - t6195);
            t6229 = (t6226 - t6196);
            t6230 = (t6227 - t6192);
            t6231 = (t6228 - t6193);
            t6232 = (t6229 - t6194);
            line(
                v,
                [t6230, t6231, t6232],
                [t6146, t6143, t6140],
                0.4000000059604645_f32,
            );
        }
        t6237 = (t6134 * 0.4000000059604645_f32);
        t6238 = (t6135 * 0.4000000059604645_f32);
        t6239 = (t6136 * 0.4000000059604645_f32);
        t6240 = (t6119 * 1.600000023841858_f32);
        t6241 = (t6118 * 1.600000023841858_f32);
        t6242 = (t6120 * 1.600000023841858_f32);
        t6243 = (t6146 * 0.800000011920929_f32);
        t6244 = other.get(4);
        t6245 = (t6243 + t6244);
        t6246 = (t6245 + t6241);
        t6247 = (t6143 * 0.800000011920929_f32);
        t6248 = (t6140 * 0.800000011920929_f32);
        t6249 = other.get(12);
        t6250 = (t6246 + t6238);
        t6251 = other.get(8);
        t6252 = (t6249 + t6248);
        t6253 = (t6251 + t6247);
        t6254 = (t6252 + t6242);
        t6255 = (t6253 + t6240);
        t6256 = (t6254 + t6239);
        t6257 = (t6255 + t6237);
        point(v, [t6250, t6257, t6256], 0.4000000059604645_f32, 1.0_f32);
        t6259 = other.get(8);
        t6260 = other.get(4);
        t6261 = (t6243 + t6260);
        t6262 = other.get(12);
        t6263 = (t6259 + t6247);
        t6264 = (t6262 + t6248);
        t6265 = (t6261 - t6241);
        t6266 = (t6263 - t6240);
        t6267 = (t6264 - t6242);
        t6268 = (t6265 + t6238);
        t6269 = (t6266 + t6237);
        t6270 = (t6267 + t6239);
        point(v, [t6268, t6269, t6270], 0.4000000059604645_f32, 1.0_f32);
        t6272 = other.get(8);
        t6273 = other.get(4);
        t6274 = (t6243 + t6273);
        t6275 = other.get(12);
        t6276 = (t6272 + t6247);
        t6277 = (t6275 + t6248);
        t6278 = (t6274 + t6241);
        t6279 = (t6276 + t6240);
        t6280 = (t6277 + t6242);
        t6281 = (t6278 - t6238);
        t6282 = (t6279 - t6237);
        t6283 = (t6280 - t6239);
        point(v, [t6281, t6282, t6283], 0.4000000059604645_f32, 1.0_f32);
        t6285 = other.get(8);
        t6286 = other.get(4);
        t6287 = (t6243 + t6286);
        t6288 = (t6285 + t6247);
        t6289 = other.get(12);
        t6290 = (t6289 + t6248);
        t6291 = (t6287 - t6241);
        t6292 = (t6288 - t6240);
        t6293 = (t6290 - t6242);
        t6294 = (t6291 - t6238);
        t6295 = (t6292 - t6237);
        t6296 = (t6293 - t6239);
        point(v, [t6294, t6295, t6296], 0.4000000059604645_f32, 1.0_f32);
    }
}
fn kind_35(v: &mut ObjectRecord, other: &mut ObjectRecord, scratch: &mut V3) {
    let mut t6301: f32 = 0.0;
    let mut t6302: f32 = 0.0;
    let mut t6303: f32 = 0.0;
    let mut t6304: f32 = 0.0;
    let mut t6305: f32 = 0.0;
    let mut t6306: f32 = 0.0;
    let mut t6307: f32 = 0.0;
    let mut t6308: f32 = 0.0;
    let mut t6309: f32 = 0.0;
    let mut t6310: bool = false;
    let mut t6311: f32 = 0.0;
    let mut t6312: f32 = 0.0;
    let mut t6313: f32 = 0.0;
    let mut t6314: f32 = 0.0;
    let mut t6315: f32 = 0.0;
    let mut t6316: f32 = 0.0;
    let mut t6317: f32 = 0.0;
    let mut t6318: f32 = 0.0;
    let mut t6319: f32 = 0.0;
    let mut t6320: f32 = 0.0;
    let mut t6321: f32 = 0.0;
    let mut t6322: f32 = 0.0;
    let mut t6323: f32 = 0.0;
    let mut t6324: f32 = 0.0;
    let mut t6325: f32 = 0.0;
    let mut t6326: f32 = 0.0;
    let mut t6327: f32 = 0.0;
    let mut t6328: f32 = 0.0;
    let mut t6329: f32 = 0.0;
    let mut t6330: f32 = 0.0;
    let mut t6331: f32 = 0.0;
    let mut t6332: f32 = 0.0;
    let mut t6333: f32 = 0.0;
    let mut t6334: f32 = 0.0;
    let mut t6335: f32 = 0.0;
    let mut t6336: f32 = 0.0;
    let mut t6337: f32 = 0.0;
    let mut t6338: f32 = 0.0;
    let mut t6339: f32 = 0.0;
    let mut t6340: f32 = 0.0;
    let mut t6341: f32 = 0.0;
    let mut t6342: f32 = 0.0;
    let mut t6343: f32 = 0.0;
    let mut t6344: f32 = 0.0;
    let mut t6345: f32 = 0.0;
    let mut t6346: f32 = 0.0;
    let mut t6347: f32 = 0.0;
    let mut t6348: f32 = 0.0;
    let mut t6349: bool = false;
    let mut t6385: bool = false;
    let mut t6432: f32 = 0.0;
    let mut t6433: f32 = 0.0;
    let mut t6434: f32 = 0.0;
    let mut t6435: f32 = 0.0;
    let mut t6436: f32 = 0.0;
    let mut t6437: f32 = 0.0;
    let mut t6438: f32 = 0.0;
    let mut t6439: f32 = 0.0;
    let mut t6440: f32 = 0.0;
    let mut t6441: f32 = 0.0;
    let mut t6442: f32 = 0.0;
    let mut t6443: f32 = 0.0;
    let mut t6444: f32 = 0.0;
    let mut t6445: f32 = 0.0;
    let mut t6446: f32 = 0.0;
    let mut t6447: f32 = 0.0;
    let mut t6448: f32 = 0.0;
    let mut t6449: f32 = 0.0;
    let mut t6450: f32 = 0.0;
    let mut t6451: f32 = 0.0;
    let mut t6452: f32 = 0.0;
    let mut t6454: f32 = 0.0;
    let mut t6455: f32 = 0.0;
    let mut t6456: f32 = 0.0;
    let mut t6457: f32 = 0.0;
    let mut t6458: f32 = 0.0;
    let mut t6459: f32 = 0.0;
    let mut t6460: f32 = 0.0;
    let mut t6461: f32 = 0.0;
    let mut t6462: f32 = 0.0;
    let mut t6463: f32 = 0.0;
    let mut t6464: f32 = 0.0;
    let mut t6465: f32 = 0.0;
    let mut t6467: f32 = 0.0;
    let mut t6468: f32 = 0.0;
    let mut t6469: f32 = 0.0;
    let mut t6470: f32 = 0.0;
    let mut t6471: f32 = 0.0;
    let mut t6472: f32 = 0.0;
    let mut t6473: f32 = 0.0;
    let mut t6474: f32 = 0.0;
    let mut t6475: f32 = 0.0;
    let mut t6476: f32 = 0.0;
    let mut t6477: f32 = 0.0;
    let mut t6478: f32 = 0.0;
    let mut t6480: f32 = 0.0;
    let mut t6481: f32 = 0.0;
    let mut t6482: f32 = 0.0;
    let mut t6483: f32 = 0.0;
    let mut t6484: f32 = 0.0;
    let mut t6485: f32 = 0.0;
    let mut t6486: f32 = 0.0;
    let mut t6487: f32 = 0.0;
    let mut t6488: f32 = 0.0;
    let mut t6489: f32 = 0.0;
    let mut t6490: f32 = 0.0;
    let mut t6491: f32 = 0.0;
    let mut t6350: bool = false;
    let mut t6386: f32 = 0.0;
    let mut t6387: f32 = 0.0;
    let mut t6388: f32 = 0.0;
    let mut t6389: f32 = 0.0;
    let mut t6390: f32 = 0.0;
    let mut t6391: f32 = 0.0;
    let mut t6392: f32 = 0.0;
    let mut t6393: f32 = 0.0;
    let mut t6394: f32 = 0.0;
    let mut t6395: f32 = 0.0;
    let mut t6396: f32 = 0.0;
    let mut t6397: f32 = 0.0;
    let mut t6398: f32 = 0.0;
    let mut t6399: f32 = 0.0;
    let mut t6400: f32 = 0.0;
    let mut t6401: f32 = 0.0;
    let mut t6402: f32 = 0.0;
    let mut t6403: f32 = 0.0;
    let mut t6404: f32 = 0.0;
    let mut t6405: f32 = 0.0;
    let mut t6406: f32 = 0.0;
    let mut t6407: f32 = 0.0;
    let mut t6408: f32 = 0.0;
    let mut t6409: f32 = 0.0;
    let mut t6410: f32 = 0.0;
    let mut t6411: f32 = 0.0;
    let mut t6412: f32 = 0.0;
    let mut t6413: f32 = 0.0;
    let mut t6414: f32 = 0.0;
    let mut t6415: f32 = 0.0;
    let mut t6416: f32 = 0.0;
    let mut t6417: f32 = 0.0;
    let mut t6418: f32 = 0.0;
    let mut t6419: f32 = 0.0;
    let mut t6420: f32 = 0.0;
    let mut t6421: f32 = 0.0;
    let mut t6422: f32 = 0.0;
    let mut t6423: f32 = 0.0;
    let mut t6424: f32 = 0.0;
    let mut t6425: f32 = 0.0;
    let mut t6426: f32 = 0.0;
    let mut t6427: f32 = 0.0;
    let mut t6351: bool = false;
    let mut t6355: f32 = 0.0;
    let mut t6356: f32 = 0.0;
    let mut t6357: f32 = 0.0;
    let mut t6358: f32 = 0.0;
    let mut t6359: f32 = 0.0;
    let mut t6360: f32 = 0.0;
    let mut t6361: f32 = 0.0;
    let mut t6362: f32 = 0.0;
    let mut t6363: f32 = 0.0;
    let mut t6364: f32 = 0.0;
    let mut t6365: f32 = 0.0;
    let mut t6366: f32 = 0.0;
    let mut t6367: f32 = 0.0;
    let mut t6368: f32 = 0.0;
    let mut t6369: f32 = 0.0;
    let mut t6370: f32 = 0.0;
    let mut t6371: f32 = 0.0;
    let mut t6372: f32 = 0.0;
    let mut t6373: f32 = 0.0;
    let mut t6374: f32 = 0.0;
    let mut t6375: f32 = 0.0;
    let mut t6376: f32 = 0.0;
    let mut t6377: f32 = 0.0;
    let mut t6378: f32 = 0.0;
    let mut t6352: f32 = 0.0;
    let mut t6353: f32 = 0.0;
    let mut t6354: f32 = 0.0;
    t6301 = (v.vec(4)[0] - other.vec(4)[0]);
    t6302 = (v.vec(4)[1] - other.vec(4)[1]);
    t6303 = (v.vec(4)[2] - other.vec(4)[2]);
    t6304 = v.get(48);
    t6305 = (t6301 * t6301);
    t6306 = (t6304 + 1.0_f32);
    t6307 = (t6303 * t6303);
    t6308 = (t6305 + t6307);
    t6309 = (t6306 * t6306);
    t6310 = !(t6309 > t6308);
    if t6310 {
    } else {
        t6311 = other.get(16);
        t6312 = other.get(20);
        t6313 = other.get(24);
        scratch[0] = t6311;
        scratch[1] = t6312;
        t6314 = (t6312 * 0.0_f32);
        scratch[2] = t6313;
        t6315 = (t6311 * 0.0_f32);
        t6316 = (t6314 - t6311);
        t6317 = (t6313 - t6314);
        t6318 = (t6313 * 0.0_f32);
        t6319 = (t6315 - t6318);
        t6320 = (t6316 * t6316);
        t6321 = (t6317 * t6317);
        t6322 = (t6319 * t6319);
        t6323 = (t6321 + t6322);
        t6324 = (t6323 + t6320);
        t6325 = sqrt(t6324);
        t6326 = (t6325 + 0.0010000000474974513_f32);
        t6327 = (t6317 / t6326);
        t6328 = (t6319 / t6326);
        t6329 = (t6316 / t6326);
        t6330 = (t6327 * t6312);
        t6331 = (t6328 * t6311);
        t6332 = (t6327 * t6313);
        t6333 = (t6331 - t6330);
        t6334 = (t6329 * t6312);
        t6335 = (t6329 * t6311);
        t6336 = (t6332 - t6335);
        t6337 = (t6328 * t6313);
        t6338 = (t6301 * t6311);
        t6339 = (t6334 - t6337);
        t6340 = (t6302 * t6312);
        t6341 = (t6301 * t6339);
        t6342 = (t6338 + t6340);
        t6343 = (t6303 * t6313);
        t6344 = (t6342 + t6343);
        t6345 = (t6333 * t6303);
        t6346 = (t6336 * t6302);
        t6347 = (t6346 + t6341);
        t6348 = (t6347 + t6345);
        t6349 = !(t6344 > -0.800000011920929_f32);
        if t6349 {
        } else {
            t6350 = !(0.800000011920929_f32 > t6344);
            if t6350 {
            } else {
                t6351 = !(1.100000023841858_f32 > t6348);
                if t6351 {
                } else {
                    t6352 = other.get(4);
                    t6353 = other.get(8);
                    t6354 = other.get(12);
                    plane(
                        v,
                        [t6352, t6353, t6354],
                        [t6327, t6328, t6329],
                        0.800000011920929_f32,
                    );
                }
                t6355 = (t6339 * 0.800000011920929_f32);
                t6356 = (t6327 * 0.4000000059604645_f32);
                t6357 = (t6328 * 0.4000000059604645_f32);
                t6358 = (t6329 * 0.4000000059604645_f32);
                t6359 = (t6336 * 0.800000011920929_f32);
                t6360 = (t6333 * 0.800000011920929_f32);
                t6361 = other.get(4);
                t6362 = (t6361 + t6355);
                t6363 = other.get(8);
                t6364 = (t6363 + t6359);
                t6365 = other.get(12);
                t6366 = (t6365 + t6360);
                t6367 = (t6362 + t6356);
                t6368 = (t6364 + t6357);
                t6369 = (t6366 + t6358);
                line(
                    v,
                    [t6367, t6368, t6369],
                    [t6311, t6312, t6313],
                    0.4000000059604645_f32,
                );
                t6370 = other.get(4);
                t6371 = other.get(8);
                t6372 = other.get(12);
                t6373 = (t6370 + t6355);
                t6374 = (t6371 + t6359);
                t6375 = (t6372 + t6360);
                t6376 = (t6373 - t6356);
                t6377 = (t6374 - t6357);
                t6378 = (t6375 - t6358);
                line(
                    v,
                    [t6376, t6377, t6378],
                    [t6311, t6312, t6313],
                    0.4000000059604645_f32,
                );
            }
        }
        t6385 = !(1.100000023841858_f32 > t6348);
        if t6385 {
        } else {
            t6386 = (t6311 * 1.600000023841858_f32);
            t6387 = (t6327 * 0.4000000059604645_f32);
            t6388 = (t6328 * 0.4000000059604645_f32);
            t6389 = (t6329 * 0.4000000059604645_f32);
            t6390 = (t6312 * 1.600000023841858_f32);
            t6391 = (t6313 * 1.600000023841858_f32);
            t6392 = other.get(4);
            t6393 = (t6386 + t6392);
            t6394 = other.get(8);
            t6395 = (t6394 + t6390);
            t6396 = other.get(12);
            t6397 = (t6396 + t6391);
            t6398 = (t6393 + t6387);
            t6399 = (t6395 + t6388);
            t6400 = (t6397 + t6389);
            line(
                v,
                [t6398, t6399, t6400],
                [t6339, t6336, t6333],
                0.4000000059604645_f32,
            );
            t6401 = other.get(4);
            t6402 = other.get(8);
            t6403 = other.get(12);
            t6404 = (t6401 - t6386);
            t6405 = (t6402 - t6390);
            t6406 = (t6403 - t6391);
            t6407 = (t6404 + t6387);
            t6408 = (t6405 + t6388);
            t6409 = (t6406 + t6389);
            line(
                v,
                [t6407, t6408, t6409],
                [t6339, t6336, t6333],
                0.4000000059604645_f32,
            );
            t6410 = other.get(4);
            t6411 = other.get(8);
            t6412 = (t6410 + t6386);
            t6413 = (t6411 + t6390);
            t6414 = other.get(12);
            t6415 = (t6414 + t6391);
            t6416 = (t6412 - t6387);
            t6417 = (t6413 - t6388);
            t6418 = (t6415 - t6389);
            line(
                v,
                [t6416, t6417, t6418],
                [t6339, t6336, t6333],
                0.4000000059604645_f32,
            );
            t6419 = other.get(4);
            t6420 = other.get(8);
            t6421 = other.get(12);
            t6422 = (t6419 - t6386);
            t6423 = (t6420 - t6390);
            t6424 = (t6421 - t6391);
            t6425 = (t6422 - t6387);
            t6426 = (t6423 - t6388);
            t6427 = (t6424 - t6389);
            line(
                v,
                [t6425, t6426, t6427],
                [t6339, t6336, t6333],
                0.4000000059604645_f32,
            );
        }
        t6432 = (t6328 * 0.4000000059604645_f32);
        t6433 = (t6329 * 0.4000000059604645_f32);
        t6434 = (t6327 * 0.4000000059604645_f32);
        t6435 = (t6312 * 1.600000023841858_f32);
        t6436 = (t6311 * 1.600000023841858_f32);
        t6437 = (t6313 * 1.600000023841858_f32);
        t6438 = (t6339 * 0.800000011920929_f32);
        t6439 = (t6336 * 0.800000011920929_f32);
        t6440 = (t6333 * 0.800000011920929_f32);
        t6441 = other.get(4);
        t6442 = (t6438 + t6441);
        t6443 = other.get(12);
        t6444 = (t6443 + t6440);
        t6445 = other.get(8);
        t6446 = (t6445 + t6439);
        t6447 = (t6442 + t6436);
        t6448 = (t6444 + t6437);
        t6449 = (t6446 + t6435);
        t6450 = (t6447 + t6434);
        t6451 = (t6448 + t6433);
        t6452 = (t6449 + t6432);
        point(v, [t6450, t6452, t6451], 0.4000000059604645_f32, 1.0_f32);
        t6454 = other.get(4);
        t6455 = other.get(8);
        t6456 = other.get(12);
        t6457 = (t6454 + t6438);
        t6458 = (t6455 + t6439);
        t6459 = (t6456 + t6440);
        t6460 = (t6457 - t6436);
        t6461 = (t6458 - t6435);
        t6462 = (t6459 - t6437);
        t6463 = (t6460 + t6434);
        t6464 = (t6461 + t6432);
        t6465 = (t6462 + t6433);
        point(v, [t6463, t6464, t6465], 0.4000000059604645_f32, 1.0_f32);
        t6467 = other.get(8);
        t6468 = other.get(4);
        t6469 = (t6438 + t6468);
        t6470 = (t6467 + t6439);
        t6471 = other.get(12);
        t6472 = (t6471 + t6440);
        t6473 = (t6469 + t6436);
        t6474 = (t6470 + t6435);
        t6475 = (t6472 + t6437);
        t6476 = (t6473 - t6434);
        t6477 = (t6474 - t6432);
        t6478 = (t6475 - t6433);
        point(v, [t6476, t6477, t6478], 0.4000000059604645_f32, 1.0_f32);
        t6480 = other.get(4);
        t6481 = other.get(8);
        t6482 = other.get(12);
        t6483 = (t6480 + t6438);
        t6484 = (t6481 + t6439);
        t6485 = (t6482 + t6440);
        t6486 = (t6483 - t6436);
        t6487 = (t6484 - t6435);
        t6488 = (t6485 - t6437);
        t6489 = (t6486 - t6434);
        t6490 = (t6487 - t6432);
        t6491 = (t6488 - t6433);
        point(v, [t6489, t6490, t6491], 0.4000000059604645_f32, 1.0_f32);
    }
}
fn kind_36(v: &mut ObjectRecord, other: &mut ObjectRecord, scratch: &mut V3) {
    let mut t6496: f32 = 0.0;
    let mut t6497: f32 = 0.0;
    let mut t6498: f32 = 0.0;
    let mut t6499: f32 = 0.0;
    let mut t6500: f32 = 0.0;
    let mut t6501: f32 = 0.0;
    let mut t6502: f32 = 0.0;
    let mut t6503: f32 = 0.0;
    let mut t6504: f32 = 0.0;
    let mut t6505: bool = false;
    let mut t6506: f32 = 0.0;
    let mut t6507: f32 = 0.0;
    let mut t6508: f32 = 0.0;
    let mut t6509: f32 = 0.0;
    let mut t6510: bool = false;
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
    let mut t6528: [f32; 3] = [0.0; 3];
    let mut t6529: f32 = 0.0;
    let mut t6530: f32 = 0.0;
    let mut t6531: f32 = 0.0;
    let mut t6532: f32 = 0.0;
    let mut t6533: f32 = 0.0;
    let mut t6534: f32 = 0.0;
    let mut t6535: f32 = 0.0;
    let mut t6536: f32 = 0.0;
    let mut t6537: f32 = 0.0;
    let mut t6538: f32 = 0.0;
    let mut t6539: f32 = 0.0;
    let mut t6540: f32 = 0.0;
    let mut t6541: f32 = 0.0;
    let mut t6542: f32 = 0.0;
    let mut t6543: f32 = 0.0;
    let mut t6544: f32 = 0.0;
    let mut t6545: f32 = 0.0;
    let mut t6546: bool = false;
    let mut t6511: f32 = 0.0;
    let mut t6512: f32 = 0.0;
    let mut t6513: f32 = 0.0;
    t6496 = (v.vec(4)[0] - other.vec(4)[0]);
    t6497 = (v.vec(4)[1] - other.vec(4)[1]);
    t6498 = (v.vec(4)[2] - other.vec(4)[2]);
    t6499 = v.get(48);
    t6500 = (t6499 + 2.799999952316284_f32);
    t6501 = (t6496 * t6496);
    t6502 = (t6498 * t6498);
    t6503 = (t6500 * t6500);
    t6504 = (t6501 + t6502);
    t6505 = !(t6503 > t6504);
    if t6505 {
    } else {
        t6506 = (t6496 * 0.0_f32);
        t6507 = (t6498 * 0.0_f32);
        t6508 = (t6506 + t6497);
        t6509 = (t6508 + t6507);
        t6510 = !(1.7000000476837158_f32 > t6509);
        if t6510 {
        } else {
            t6511 = other.get(4);
            t6512 = other.get(8);
            t6513 = other.get(12);
            line(
                v,
                [t6511, t6512, t6513],
                [0.0_f32, 1.0_f32, 0.0_f32],
                0.699999988079071_f32,
            );
        }
        t6514 = (0.0_f32 * 0.4000000059604645_f32);
        t6515 = (1.0_f32 * 0.4000000059604645_f32);
        t6516 = (0.0_f32 * 0.4000000059604645_f32);
        t6517 = other.get(4);
        t6518 = (t6514 + t6517);
        t6519 = other.get(8);
        t6520 = (t6515 + t6519);
        t6521 = other.get(12);
        t6522 = (t6516 + t6521);
        t6523 = other.get(32);
        t6524 = -(t6523);
        t6528 = point(v, [t6518, t6520, t6522], 0.800000011920929_f32, t6524);
        t6529 = other.get(32);
        t6530 = (t6529 * 100.0_f32);
        t6531 = (1.0_f32 / t6530);
        t6532 = (t6528[0] * t6531);
        t6533 = (t6528[1] * t6531);
        t6534 = (t6528[2] * t6531);
        t6535 = other.get(36);
        t6536 = (t6535 - t6532);
        other.set(36, t6536);
        t6537 = other.get(40);
        t6538 = (t6537 - t6533);
        other.set(40, t6538);
        t6539 = other.get(44);
        t6540 = (t6539 - t6534);
        other.set(44, t6540);
        t6541 = (t6536 * t6536);
        t6542 = (t6538 * t6538);
        t6543 = (t6540 * t6540);
        t6544 = (t6541 + t6542);
        t6545 = (t6544 + t6543);
        t6546 = !(t6545 > 0.0_f32);
        if t6546 {
        } else {
            other.raw[29] = 1;
        }
    }
}
pub fn dispatch(v: &mut ObjectRecord, other: &mut ObjectRecord, scratch: &mut V3) {
    match other.raw[0] {
        1 => kind_1(v, other, scratch),
        2 => kind_2(v, other, scratch),
        3 => kind_3(v, other, scratch),
        4 => kind_4(v, other, scratch),
        5 => kind_5(v, other, scratch),
        6 => kind_6(v, other, scratch),
        7 => kind_7(v, other, scratch),
        8 => kind_8(v, other, scratch),
        9 => kind_9(v, other, scratch),
        10 => kind_10(v, other, scratch),
        11 => kind_11(v, other, scratch),
        12 => kind_12(v, other, scratch),
        13 => kind_13(v, other, scratch),
        14 => kind_14(v, other, scratch),
        15 => kind_15(v, other, scratch),
        16 => kind_16(v, other, scratch),
        17 => kind_17(v, other, scratch),
        18 => kind_18(v, other, scratch),
        19 => kind_19(v, other, scratch),
        20 => kind_20(v, other, scratch),
        21 => kind_21(v, other, scratch),
        22 => kind_22(v, other, scratch),
        23 => kind_23(v, other, scratch),
        24 => kind_24(v, other, scratch),
        25 => kind_25(v, other, scratch),
        26 => kind_26(v, other, scratch),
        27 => kind_27(v, other, scratch),
        28 => kind_28(v, other, scratch),
        29 => kind_29(v, other, scratch),
        30 => kind_30(v, other, scratch),
        31 => kind_31(v, other, scratch),
        34 => kind_34(v, other, scratch),
        35 => kind_35(v, other, scratch),
        36 => kind_36(v, other, scratch),
        _ => panic!("unsupported cone geometry"),
    }
}
