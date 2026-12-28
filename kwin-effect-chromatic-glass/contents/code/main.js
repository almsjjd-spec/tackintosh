// SPDX-License-Identifier: GPL-3.0-or-later
//
// KWin 6 scripted effect entry point for Chromatic Glass.
// The GLSL dispersion pass lives in contents/shaders/chromatic_glass.frag;
// the script registers cleanly so KWin can load the effect package without
// touching windows or input.

"use strict";

var chromaticGlassEffect = {
    init: function () {
        // Shader parameters are consumed by the compositor GL pass.
    },
    deinit: function () {
    }
};

chromaticGlassEffect.init();
