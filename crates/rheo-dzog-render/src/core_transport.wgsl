// HM5 core GPU surface transport: one explicit contact-diffusion step over
// the uploaded pre-space atlas. Mirrors core `CoreSurfaceTransport::project`.

struct TransportParams {
    region_count: u32,
    channel_count: u32,
    contact_count: u32,
    pad0: u32,
    diffusivity: f32,
    pad1: f32,
    pad2: f32,
    pad3: f32,
};

@group(0) @binding(0) var<uniform> params: TransportParams;
@group(0) @binding(1) var<storage, read> region_ids: array<u32>;
@group(0) @binding(2) var<storage, read> region_meta: array<f32>;
@group(0) @binding(3) var<storage, read> p_sets: array<f32>;
@group(0) @binding(4) var<storage, read> contact_from: array<u32>;
@group(0) @binding(5) var<storage, read> contact_to: array<u32>;
@group(0) @binding(6) var<storage, read> contact_weight: array<f32>;
@group(0) @binding(7) var<storage, read_write> output: array<f32>;

@compute @workgroup_size(1)
fn transport() {
    let n = min(params.region_count, 64u);
    var weights: array<f32, 64>;
    var direct: array<f32, 64>;
    var transported: array<f32, 64>;
    var total_weight = 0.0;
    for (var i = 0u; i < n; i = i + 1u) {
        let base = (i * params.channel_count) * 2u;
        let weight = max(p_sets[base], 0.0);
        weights[i] = weight;
        total_weight = total_weight + weight;
    }
    if (total_weight <= 1.0e-7) {
        output[0] = 0.0;
        return;
    }
    for (var i = 0u; i < n; i = i + 1u) {
        direct[i] = weights[i] / total_weight;
    }
    for (var i = 0u; i < n; i = i + 1u) {
        let id_i = region_ids[i];
        var sum_weight = 0.0;
        var neighbor_sum = 0.0;
        for (var k = 0u; k < params.contact_count; k = k + 1u) {
            let from_id = contact_from[k];
            let to_id = contact_to[k];
            if (from_id != id_i || to_id == id_i) {
                continue;
            }
            var to_index = 0u;
            for (var j = 0u; j < n; j = j + 1u) {
                if (region_ids[j] == to_id) {
                    to_index = j;
                    break;
                }
            }
            let re = contact_weight[k * 2u];
            let im = contact_weight[k * 2u + 1u];
            let weight = sqrt(re * re + im * im);
            if (weight <= 1.0e-7) {
                continue;
            }
            sum_weight = sum_weight + weight;
            neighbor_sum = neighbor_sum + weight * direct[to_index];
        }
        let neighbor_avg = select(direct[i], neighbor_sum / max(sum_weight, 1.0e-7), sum_weight > 1.0e-7);
        transported[i] = (1.0 - params.diffusivity) * direct[i] + params.diffusivity * neighbor_avg;
    }
    var transport_sum = 0.0;
    for (var i = 0u; i < n; i = i + 1u) {
        transport_sum = transport_sum + transported[i];
    }
    if (transport_sum <= 1.0e-7) {
        output[0] = 0.0;
        return;
    }
    for (var i = 0u; i < n; i = i + 1u) {
        transported[i] = transported[i] / transport_sum;
    }
    var luma_mean = 0.0;
    var luma_contrast = 0.0;
    var saturation = 0.0;
    var material_luma = 0.0;
    var residual = 0.0;
    for (var i = 0u; i < n; i = i + 1u) {
        let ch3 = p_sets[(i * params.channel_count + 3u) * 2u];
        let ch4 = p_sets[(i * params.channel_count + 4u) * 2u];
        let ch9 = clamp(p_sets[(i * params.channel_count + 9u) * 2u], 0.0, 1.0);
        let ch10 = clamp(p_sets[(i * params.channel_count + 10u) * 2u], 0.0, 1.0);
        let vis = transported[i];
        luma_mean = luma_mean + vis * max(ch3, 0.0);
        luma_contrast = luma_contrast + vis * max(ch4, 0.0);
        saturation = saturation + vis * ch10;
        material_luma = material_luma + vis * ch9;
        residual = residual + abs(vis - direct[i]) + abs(vis * ch3 - direct[i] * ch3);
    }
    residual = residual / f32(n);
    output[0] = total_weight;
    output[1] = luma_mean;
    output[2] = luma_contrast;
    output[3] = saturation;
    output[4] = material_luma;
    output[5] = residual;
    for (var i = 0u; i < n; i = i + 1u) {
        let id_i = region_ids[i];
        let ch3 = max(p_sets[(i * params.channel_count + 3u) * 2u], 0.0);
        let ch9 = clamp(p_sets[(i * params.channel_count + 9u) * 2u], 0.0, 1.0);
        let ch10 = clamp(p_sets[(i * params.channel_count + 10u) * 2u], 0.0, 1.0);
        var contact_support = 0.0;
        for (var k = 0u; k < params.contact_count; k = k + 1u) {
            if (contact_from[k] != id_i) {
                continue;
            }
            let to_id = contact_to[k];
            var to_index = 0u;
            for (var j = 0u; j < n; j = j + 1u) {
                if (region_ids[j] == to_id) {
                    to_index = j;
                    break;
                }
            }
            let re = contact_weight[k * 2u];
            let im = contact_weight[k * 2u + 1u];
            contact_support = contact_support + sqrt(re * re + im * im) * transported[to_index];
        }
        let base_out = 6u + i * 5u;
        output[base_out] = transported[i];
        output[base_out + 1u] = transported[i] * ch3;
        output[base_out + 2u] = ch9;
        output[base_out + 3u] = ch10;
        output[base_out + 4u] = contact_support;
    }
}
