// Content-Adaptive Hardware VRS Tier 2 Shading Rate Image Classifier (Clancy for GTX)
//
// Evaluates perceptual luminance + chromatic gradients (log2 space, works for both HDR and SDR)
// across every pixel pair inside each hardware VRS tile (typically 16x16 on Turing/Ampere/Ada/RDNA2+).
// High-contrast details (in-game phone, text, HUD elements, signs, faces, foliage edges) stay at
// native 1x1, while smooth horizontal/vertical or flat regions (sky, roads, shaded walls, fog) use
// directional 2x1 / 1x2 or coarse 2x2 shading rates.
//
// Compiled with:
//   dxc -T cs_6_6 -E main -HV 2021 -O3 -Qstrip_reflect -Qstrip_debug vrs_classify.hlsl -Fo vrs_classify.dxil

cbuffer Params : register(b0) {
    uint renderW;
    uint renderH;
    uint vecW;
    uint vecH;
    uint tileSize;
    uint flags;        // bit 0: performance/aggressive, bit 1: hasMotion, bit 2: hdr
    float motionScaleX;
    float motionScaleY;
};

Texture2D<float4> gColor  : register(t0);
Texture2D<float2> gMotion : register(t1);
RWTexture2D<uint> gSri    : register(u0);

static const uint RATE_1X1 = 0x0u;
static const uint RATE_1X2 = 0x1u;
static const uint RATE_2X1 = 0x4u;
static const uint RATE_2X2 = 0x5u;

groupshared float3 sLogRgb[16][16];
groupshared float  sMaxX[4];
groupshared float  sMaxY[4];
groupshared float  sSumX[4];
groupshared float  sSumY[4];
groupshared float  sMotSum[4];

float3 toPerceptual(float3 rgb) {
    // Sanitize NaN/Inf and negative HDR values; log2(1 + x) gives Weber-Fechner perceptual
    // sensitivity uniformly across dark shadows, midtones, and bright HDR phone/neon highlights.
    float3 clean = (isfinite(rgb.x) && isfinite(rgb.y) && isfinite(rgb.z)) ? max(rgb, 0.0) : float3(0.0, 0.0, 0.0);
    return log2(1.0 + clean);
}

float edgeContrast(float3 a, float3 b) {
    float3 diff = a - b;
    float dLuma = abs(dot(diff, float3(0.2126, 0.7152, 0.0722)));
    float3 ad = abs(diff);
    float dChroma = max(ad.r, max(ad.g, ad.b));
    return max(dLuma, 0.75 * dChroma);
}

[numthreads(8, 8, 1)]
void main(uint3 gid : SV_GroupID, uint3 gtid : SV_GroupThreadID, uint gidx : SV_GroupIndex) {
    uint ts = max(tileSize, 8u);
    uint originX = gid.x * ts;
    uint originY = gid.y * ts;
    // Tiles beyond the active DRS/FSR render sub-rect stay 1x1 (covering full RT backing dimensions safely).
    if (originX >= renderW || originY >= renderH) {
        if (gidx == 0u) {
            gSri[gid.xy] = RATE_1X1;
        }
        return;
    }
    uint maxXCoord = renderW > 0u ? (renderW - 1u) : 0u;
    uint maxYCoord = renderH > 0u ? (renderH - 1u) : 0u;

    float localMaxX = 0.0;
    float localMaxY = 0.0;
    float localSumX = 0.0;
    float localSumY = 0.0;

    if (ts == 16u) {
        // Fast path for 16x16 tiles (Turing / Ampere / Ada / RDNA2+ / Arc): each thread loads 2x2 pixels.
        uint lx0 = gtid.x * 2u;
        uint ly0 = gtid.y * 2u;
        [unroll]
        for (uint oy = 0u; oy < 2u; ++oy) {
            uint py = min(originY + ly0 + oy, maxYCoord);
            [unroll]
            for (uint ox = 0u; ox < 2u; ++ox) {
                uint px = min(originX + lx0 + ox, maxXCoord);
                sLogRgb[ly0 + oy][lx0 + ox] = toPerceptual(gColor.Load(int3(px, py, 0)).rgb);
            }
        }
        GroupMemoryBarrierWithGroupSync();

        [unroll]
        for (uint oy = 0u; oy < 2u; ++oy) {
            uint ly = ly0 + oy;
            [unroll]
            for (uint ox = 0u; ox < 2u; ++ox) {
                uint lx = lx0 + ox;
                float3 c = sLogRgb[ly][lx];
                if (lx < 15u) {
                    float gx = edgeContrast(c, sLogRgb[ly][lx + 1u]);
                    localMaxX = max(localMaxX, gx);
                    localSumX += gx;
                }
                if (ly < 15u) {
                    float gy = edgeContrast(c, sLogRgb[ly + 1u][lx]);
                    localMaxY = max(localMaxY, gy);
                    localSumY += gy;
                }
            }
        }
    } else {
        // Generic fallback for 8x8 or 32x32 hardware VRS tiles.
        uint step = max(ts / 8u, 1u);
        uint bx = originX + gtid.x * step;
        uint by = originY + gtid.y * step;
        for (uint oy = 0u; oy < step; ++oy) {
            uint py = min(by + oy, maxYCoord);
            uint py1 = min(py + 1u, maxYCoord);
            for (uint ox = 0u; ox < step; ++ox) {
                uint px = min(bx + ox, maxXCoord);
                uint px1 = min(px + 1u, maxXCoord);
                float3 c = toPerceptual(gColor.Load(int3(px, py, 0)).rgb);
                float3 cx = toPerceptual(gColor.Load(int3(px1, py, 0)).rgb);
                float3 cy = toPerceptual(gColor.Load(int3(px, py1, 0)).rgb);
                float gx = edgeContrast(c, cx);
                float gy = edgeContrast(c, cy);
                localMaxX = max(localMaxX, gx);
                localMaxY = max(localMaxY, gy);
                localSumX += gx;
                localSumY += gy;
            }
        }
    }

    // Optional sparse motion magnitude (16 samples across the tile) when sanitized motion vectors exist.
    float localMot = 0.0;
    if ((flags & 2u) != 0u && vecW > 0u && vecH > 0u && gtid.x < 4u && gtid.y < 4u) {
        uint px = min(originX + (gtid.x * ts) / 4u + ts / 8u, maxXCoord);
        uint py = min(originY + (gtid.y * ts) / 4u + ts / 8u, maxYCoord);
        uint vx = min((px * vecW) / max(renderW, 1u), vecW - 1u);
        uint vy = min((py * vecH) / max(renderH, 1u), vecH - 1u);
        float2 mv = gMotion.Load(int3(vx, vy, 0));
        if (isfinite(mv.x) && isfinite(mv.y)) {
            float2 pxVel = mv * float2(motionScaleX, motionScaleY);
            localMot = length(pxVel);
        }
    }

    // Wave-level reduction across the 64 threads (at most 4 waves even on wave-16 hardware).
    uint lanes = WaveGetLaneCount();
    uint waveIdx = gidx / lanes;
    uint waveCount = (64u + lanes - 1u) / lanes;

    float wMaxX = WaveActiveMax(localMaxX);
    float wMaxY = WaveActiveMax(localMaxY);
    float wSumX = WaveActiveSum(localSumX);
    float wSumY = WaveActiveSum(localSumY);
    float wMot  = WaveActiveSum(localMot);

    if (WaveIsFirstLane()) {
        sMaxX[waveIdx] = wMaxX;
        sMaxY[waveIdx] = wMaxY;
        sSumX[waveIdx] = wSumX;
        sSumY[waveIdx] = wSumY;
        sMotSum[waveIdx] = wMot;
    }
    GroupMemoryBarrierWithGroupSync();

    if (gidx == 0u) {
        float maxGx = 0.0;
        float maxGy = 0.0;
        float sumGx = 0.0;
        float sumGy = 0.0;
        float sumMot = 0.0;
        for (uint w = 0u; w < waveCount; ++w) {
            maxGx = max(maxGx, sMaxX[w]);
            maxGy = max(maxGy, sMaxY[w]);
            sumGx += sSumX[w];
            sumGy += sSumY[w];
            sumMot += sMotSum[w];
        }

        float pairs = (ts == 16u) ? 240.0 : float(ts * ts);
        float avgGx = sumGx / pairs;
        float avgGy = sumGy / pairs;
        float avgMot = sumMot / 16.0;

        bool aggressive = (flags & 1u) != 0u;
        // Perceptual log2-contrast thresholds:
        // Balanced keeps phone, text, signs, wires, faces, and crisp edges strictly 1x1.
        // Performance relaxes mid-contrast surfaces while STILL locking sharp text/UI edges to 1x1.
        float t1x1 = aggressive ? 0.110 : 0.065;
        float t2x2 = aggressive ? 0.042 : 0.022;
        float tAvg = aggressive ? 0.022 : 0.012;

        // Gentle velocity boost during fast camera pans / high-speed driving ONLY on low/mid-contrast tiles
        // (never degrades stark high-contrast text/phone/signs).
        if ((flags & 2u) != 0u && avgMot > 4.0 && max(maxGx, maxGy) < t1x1 * 2.2) {
            t1x1 *= 1.35;
            t2x2 *= 1.45;
            tAvg *= 1.35;
        }

        bool needX = (maxGx > t1x1) || (avgGx > tAvg);
        bool needY = (maxGy > t1x1) || (avgGy > tAvg);
        bool flatX = (maxGx <= t2x2) && (avgGx <= tAvg * 0.5);
        bool flatY = (maxGy <= t2x2) && (avgGy <= tAvg * 0.5);

        uint rate;
        if (needX && needY) {
            rate = RATE_1X1;
        } else if (flatX && flatY) {
            rate = RATE_2X2;
        } else if (!needX && needY) {
            rate = RATE_2X1;
        } else if (needX && !needY) {
            rate = RATE_1X2;
        } else {
            // Moderate detail on both axes: coarsen only the smoother axis.
            rate = (maxGx <= maxGy) ? RATE_2X1 : RATE_1X2;
        }

        gSri[gid.xy] = rate;
    }
}
