@fragment
fn fs_main(in: Puff) -> @location(0) vec4<f32> {
    // **`MERCS_PLUMES_F16=on`: `plumes.wgsl`'s `fs_main` in 16-bit maths**
    // (the android lane, 2026-11-28; `plumes.rs`, `sixteen`). Branch for
    // branch the same pixel, its colour, light, density and fog in `f16`
    // (Mali runs two of them in one 32-bit lane), while everything that
    // places a read stays 32-bit: the disc's corner as it reaches the noise,
    // the noise's coordinates and its lattice (`lattice`, `puff_noise`,
    // unchanged above), the clock's churn and the marks' hashes. The
    // varyings and the output stay 32-bit. Carry any change to the 32-bit
    // `fs_main` across: the test `the_f16_twin_matches_its_source` holds the
    // hash of the text this was written from.
    let c = in.corner;
    let r2 = dot(c, c);
    if r2 >= 1.0 {
        discard;
    }
    let ch = vec2<f16>(c);
    let r2h = f16(r2);
    // Each puff's texture its own (`spin_of`, worked out at its corners).
    let offset = in.spin.xy;
    let spun = vec2<f32>(c.x * in.spin.z - c.y * in.spin.w, c.x * in.spin.w + c.y * in.spin.z);
    let colour_in = vec4<f16>(in.colour);
    let visible = f16(in.look.x);
    if in.look.z > 8.5 {
        // A round glow: light falling off from its middle.
        return vec4<f32>(vec4<f16>(colour_in.rgb * exp(-r2h * 3.0) * visible, 0.0));
    }
    if in.look.z > 7.5 {
        // A bolt's streak or trail: as a beam's, fading to its tail.
        let across = abs(ch.x);
        let toward_head = ch.y * 0.5 + 0.5;
        let profile = exp(-across * across * 3.5) * toward_head;
        return vec4<f32>(vec4<f16>(colour_in.rgb * profile * visible, 0.0));
    }
    if in.look.z > 6.5 {
        // A laser's beam: light across its width, softest at its edge.
        let across = abs(ch.x);
        let profile = exp(-across * across * 3.5);
        return vec4<f32>(vec4<f16>(colour_in.rgb * profile * visible, 0.0));
    }
    if in.look.z > 5.5 {
        // A PPC's spark: a line of light the streak's whole length.
        let across = abs(ch.x);
        let core = exp(-across * across * 120.0);
        let halo = exp(-across * across * 6.0) * 0.22;
        let ends = 1.0 - smoothstep(f16(0.55), f16(1.0), abs(ch.y));
        let light = (vec3<f16>(1.6) * core + colour_in.rgb * halo) * ends;
        return vec4<f32>(vec4<f16>(light * visible, 0.0));
    }
    if in.look.z > 4.5 {
        // A PPC's sear: a ragged ring of light at its rim, added. Its
        // bearing reaches the noise, so it is 32-bit.
        let rho = sqrt(r2);
        let bearing = c / max(rho, 0.0001);
        let ragged = f16(0.6 * lattice(bearing * 3.0 + offset) + 0.4 * lattice(bearing * 9.0 + offset.yx));
        let rim = 0.62 + 0.25 * ragged;
        let noise = f16(puff_noise(spun, offset));
        let ring = (1.0 - smoothstep(f16(0.0), f16(0.12), abs(f16(rho) - rim))) * (0.6 + 0.4 * noise);
        return vec4<f32>(vec4<f16>(colour_in.rgb * ring * visible, 0.0));
    }
    if in.look.z > 2.5 {
        // An explosion's flash, fireball or flame puff, jagged rather than
        // round: its edge thrown out in licks by layered noise read round
        // its rim (32-bit, the noise's coordinates), the rest 16-bit.
        let rho = sqrt(r2);
        let bearing = c / max(rho, 0.0001);
        let churn = offset + vec2<f32>(frame.forward.w * 0.7, -frame.forward.w * 1.1);
        let ragged = f16(0.5 * lattice(bearing * 2.0 + churn)
            + 0.3 * lattice(bearing * 5.0 + churn.yx * 1.7)
            + 0.2 * lattice(bearing * 11.0 + churn * 2.3));
        let rhoh = f16(rho);
        let edge = 0.42 + 0.55 * ragged;
        let body = (1.0 - smoothstep(edge - 0.2, edge, rhoh)) + 0.18 * exp(-r2h * 3.0) * (1.0 - smoothstep(edge, f16(1.0), rhoh));
        let swirl = f16(0.5 * lattice(spun * 3.0 + churn)
            + 0.3 * lattice(spun * 7.0 - churn)
            + 0.2 * lattice(spun * 15.0 + churn.yx));
        let hot = smoothstep(f16(0.3), f16(0.85), swirl + 0.45 * (1.0 - rhoh));
        let shade = mix(vec3<f16>(0.42, 0.22, 0.14), vec3<f16>(1.25, 1.15, 1.0), hot);
        let light = colour_in.rgb * shade * body * mix(f16(0.3), f16(1.0), hot) * visible;
        let a = colour_in.a * body * mix(f16(0.55), f16(1.0), hot) * visible;
        return vec4<f32>(vec4<f16>(light, a));
    }
    if in.look.z > 1.5 {
        // A blast mark: the burn's reach wandering by bearing (32-bit, the
        // noise's coordinates), the scrapes and the cover 16-bit.
        let mark = u32(round(in.look.y));
        let rho = sqrt(r2);
        let bearing = c / max(rho, 0.0001);
        let wander = f16(0.6 * lattice(bearing * 1.7 + offset) + 0.4 * lattice(bearing * 4.3 + offset.yx));
        let reach = mix(f16(MARK_REACH.x), f16(MARK_REACH.y), wander);
        let noise = f16(puff_noise(spun, offset));
        let rhoh = f16(rho);
        let burn = 1.0 - smoothstep(reach * 0.55, reach, rhoh + (noise - 0.5) * 0.12);
        let scorched = 1.0 - smoothstep(f16(0.0), reach * 0.45, rhoh);
        var scrape = f16(0.0);
        for (var k = 0u; k < MARK_SCRAPES; k++) {
            let way = f16(random(mark, k, 33u)) * 6.2831853;
            let d = vec2<f16>(cos(way), sin(way));
            let length = mix(f16(0.65), f16(1.0), f16(random(mark, k, 34u)));
            let along = dot(ch, d);
            let off = abs(ch.x * d.y - ch.y * d.x);
            if along > reach * 0.3 && along < length {
                let taper = 1.0 - along / length;
                let width = mix(f16(0.035), f16(0.07), f16(random(mark, k, 35u))) * (0.4 + taper);
                let line = (1.0 - smoothstep(width * 0.4, width, off)) * pow(taper, f16(0.6));
                scrape = max(scrape, line * mix(f16(0.6), f16(0.9), f16(random(mark, k, 36u))));
            }
        }
        let cover = max(burn * mix(f16(0.8), f16(1.0), scorched), scrape);
        let a = colour_in.a * cover * (0.78 + 0.22 * noise) * visible;
        return vec4<f32>(vec4<f16>(colour_in.rgb * a, a));
    }
    if in.look.z > 0.5 {
        // A flame's tongue, round below and pointed above: its light,
        // softest at its rim and torn by the texture, faded by the fog.
        let tongue = vec2<f16>(ch.x * (1.0 + 0.8 * max(ch.y, f16(0.0))), ch.y);
        let noise = f16(puff_noise(spun, offset));
        let core = exp(-dot(tongue, tongue) * 3.6) * smoothstep(f16(0.2), f16(0.8), noise + 0.3 * (1.0 - r2h));
        return vec4<f32>(vec4<f16>(colour_in.rgb * core * visible, 0.0));
    }
    // A ball of smoke: its rounded side towards the eye, billowed by its
    // texture so its surface is lumpy rather than smooth.
    let towards = vec3<f16>(-frame.forward.xyz);
    let noise = f16(puff_noise(spun, offset));
    let bulge = (noise - 0.5) * 0.5;
    let n = normalize((vec3<f16>(in.right.xyz) * ch.x + vec3<f16>(in.up) * ch.y) * (1.0 + bulge) + towards * sqrt(1.0 - r2h));
    // The sky's light, less underneath; the sun's, falling off round the
    // ball's far side; the ground's bounce from below.
    var light = vec3<f16>(frame.ambient.rgb) * mix(f16(0.55), f16(1.0), n.y * 0.5 + 0.5);
    if frame.sun.w > 0.5 {
        let to_sun = vec3<f16>(-frame.sun.xyz);
        let wrap = clamp(dot(n, to_sun) * 0.5 + 0.5, f16(0.0), f16(1.0));
        // Its edge lit through when the sun is behind it.
        let through = f16(in.right.w) * (1.0 - sqrt(1.0 - r2h)) * 0.6;
        light += vec3<f16>(frame.sun_colour.rgb) * (pow(wrap, f16(1.6)) + through);
    }
    if frame.fill.w > 0.5 {
        let wrap = clamp(dot(n, vec3<f16>(-frame.fill.xyz)) * 0.5 + 0.5, f16(0.0), f16(1.0));
        light += vec3<f16>(frame.fill_colour.rgb) * wrap * wrap * 0.7;
    }
    light = mix(light, vec3<f16>(dot(light, vec3<f16>(0.2126, 0.7152, 0.0722))), vec3<f16>(f16(DESATURATE)));
    // An explosion's smoke takes the fire's light on its underside.
    let underside = select(f16(1.0), mix(f16(1.7), f16(0.25), n.y * 0.5 + 0.5), in.look.z > 0.1);
    var colour = colour_in.rgb * light + vec3<f16>(in.glow) * underside;
    let share = 1.0 - visible;
    colour = mix(colour, vec3<f16>(in.fog), vec3<f16>(share));
    let density = exp(-r2h * 2.6) * smoothstep(f16(0.15), f16(0.75), noise + 0.25 * (1.0 - r2h));
    let a = clamp(colour_in.a * density, f16(0.0), f16(1.0));
    return vec4<f32>(vec4<f16>(colour * a, a));
}
