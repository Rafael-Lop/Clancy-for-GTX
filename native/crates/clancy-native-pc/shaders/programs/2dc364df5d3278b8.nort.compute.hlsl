// 2dc364df5d3278b8 (Clancy for GTX no-ray-tracing fast path), compute:
// Screen-Space Radiance Probe GI sampling when DXR 1.1 ray tracing is OFF and `estimate_raise`
// immediately replaces the diffuse GI output downstream of `34fb51b8a0312e82`.
//
// Preserves 100% identical PSV0 resource declarations (drops into existing render.pack builds via
// `render/renewed.rs` with zero pack rebuild) and preserves 100% bit-exact outputs for:
// - outMetaTex  (uavTab1_352): probe age + bentDotN + noProbeFound flag
// - outSpec1Tex (uavTab1_384): specular octahedral probe atlas lobe 1
// - outSpec2Tex (uavTab1_416): specular octahedral probe atlas lobe 2
// - outHalfTex  (uavTab1_512): half-resolution 6-5-5 probe depth-offset (even pixels)
//
// Eliminates wasted diffuse-only work on non-RT GPUs:
// - Skips `hfTexA` / `hfTexB` texture samples and heightfield tint computation
// - Skips top-4 reservoir tracking (`exp2(log2(u) / w)`) inside the 6-pass probe loop (keeps exact `selectedProbe`)
// - Skips all 5 iterations of L2 SH evaluation (`shBuf` loads + 135 FMAs/pixel) and SH basis setup
// - Skips `skyMapTex` sampling, distant ambient tint, exposure scaling, and RGB9E5 packing
//
// Based on Clancy's `2dc364df5d3278b8.compute.hlsl` (GPL-3.0-or-later).
// Compiled with:
//   dxc -T cs_6_6 -E main -HV 2021 -O3 -Qstrip_reflect -Qstrip_debug -DCLANCY_VIEW_HEAP_SIZE=1000000u -I pack/shaders/replace ...

#include "view_heap_layout.hlsli"

cbuffer UserData : register(b0, space0)
{
    uint4 ud[2];
};

#ifdef CLANCY_PACK_TABLES
cbuffer Main : register(b128, space1) { uint4 cbMain_d_rows[32]; };
uint4 cbMain_d(uint i) { return cbMain_d_rows[i]; }
cbuffer Tile : register(b129, space1) { uint4 cbTile_d_rows[181]; };
uint4 cbTile_d(uint i) { return cbTile_d_rows[i]; }
cbuffer Cam : register(b130, space1) { uint4 cbCam_d_rows[13]; };
uint4 cbCam_d(uint i) { return cbCam_d_rows[i]; }

ByteAddressBuffer giBuf  : register(t128, space1);
ByteAddressBuffer envBuf : register(t129, space1);
ByteAddressBuffer expBuf : register(t130, space1);
ByteAddressBuffer camBuf : register(t131, space1);

uint raw_shift_at(uint slot) { return ((ud[1].w >> (2u * slot)) & 3u) << 2u; }
#define giBuf_shift    raw_shift_at(0u)
#define envBuf_shift   raw_shift_at(1u)
#define expBuf_shift   raw_shift_at(2u)
#define camBuf_shift   raw_shift_at(3u)
#define probeBuf_shift raw_shift_at(15u)
#define shBuf_shift    raw_shift_at(14u)

ByteAddressBuffer probeBuf          : register(t0, space2);
ByteAddressBuffer shBuf             : register(t1, space2);
Texture2D<float4> bentNormTex       : register(t2, space2);
Texture2D<float4> probeAtlasTex     : register(t3, space2);
Texture2D<float4> depthTex          : register(t4, space2);
Texture2D<float4> altDepthTex       : register(t5, space2);
Buffer<float4>    probeAgeBuf       : register(t6, space2);
Buffer<float4>    noiseBuf          : register(t7, space2);
Texture2D<float4> hfTexA            : register(t8, space2);
Texture2D<uint4>  tileMaskTex       : register(t9, space2);
Texture2D<uint4>  gbufMatTex        : register(t10, space2);
Texture2D<float4> skyMapTex         : register(t11, space2);
Texture2D<float4> hfTexB            : register(t12, space2);
Buffer<float4>    probeColorBuf     : register(t13, space2);
Buffer<float4>    tileListBuf       : register(t14, space2);
Texture2D<float4> gbufNormRoughTex  : register(t15, space2);
Texture2D<uint4>  giFlagsTex        : register(t16, space2);
Texture2D<float4> gbufSpecNormTex   : register(t17, space2);

RWTexture2D<float4> uavTab1_448 : register(u0, space2);
RWTexture2D<float4> uavTab1_480 : register(u1, space2);
RWTexture2D<float4> uavTab1_384 : register(u2, space2);
RWTexture2D<float4> uavTab1_352 : register(u3, space2);
RWTexture2D<float4> uavTab1_416 : register(u4, space2);
RWTexture2D<float4> uavTab1_512 : register(u5, space2);

void open_views() {}
#else
static ByteAddressBuffer cbMain_d_view; static uint cbMain_d_at;
uint4 cbMain_d(uint i) { return cbMain_d_view.Load4(cbMain_d_at + (i << 4u)); }

static ByteAddressBuffer cbTile_d_view; static uint cbTile_d_at;
uint4 cbTile_d(uint i) { return cbTile_d_view.Load4(cbTile_d_at + (i << 4u)); }

static ByteAddressBuffer cbCam_d_view; static uint cbCam_d_at;
uint4 cbCam_d(uint i) { return cbCam_d_view.Load4(cbCam_d_at + (i << 4u)); }

static ByteAddressBuffer camBuf; static uint camBuf_shift;
static ByteAddressBuffer giBuf; static uint giBuf_shift;
static ByteAddressBuffer envBuf; static uint envBuf_shift;
static ByteAddressBuffer expBuf; static uint expBuf_shift;

static ByteAddressBuffer probeBuf; static uint probeBuf_shift;
static ByteAddressBuffer shBuf; static uint shBuf_shift;
static Buffer<float4> tileListBuf;
static Texture2D<float4> depthTex;
static Texture2D<uint4> tileMaskTex;
static Texture2D<float4> altDepthTex;
static Texture2D<float4> gbufNormRoughTex;
static Texture2D<uint4> gbufMatTex;
static Buffer<float4> noiseBuf;
static Texture2D<float4> hfTexA;
static Texture2D<float4> hfTexB;
static Texture2D<float4> bentNormTex;
static Texture2D<float4> skyMapTex;
static Buffer<float4> probeAgeBuf;
static Texture2D<uint4> giFlagsTex;
static Texture2D<float4> probeAtlasTex;
static Texture2D<float4> gbufSpecNormTex;
static Buffer<float4> probeColorBuf;

static RWTexture2D<float4> uavTab1_352;
static RWTexture2D<float4> uavTab1_384;
static RWTexture2D<float4> uavTab1_416;
static RWTexture2D<float4> uavTab1_448;
static RWTexture2D<float4> uavTab1_480;
static RWTexture2D<float4> uavTab1_512;

ByteAddressBuffer t_tables : register(t252, space1);
ByteAddressBuffer view_shifts : register(t253, space1);

uint list_word(uint t, uint b) { return t_tables.Load((((t == 0u ? ud[1].x : ud[1].y) + b) >> 5u) << 2u); }

void open_cbv(uint e, out ByteAddressBuffer view, out uint at)
{
    bool placed = (e >> 31u) != 0u;
    ByteAddressBuffer r = ResourceDescriptorHeap[min(placed ? HEAP_VIEW_SLOT : e, NULL_SLOT)];
    view = r;
    at = placed ? (e << 4u) : 0u;
}

void open_views()
{
    open_cbv(list_word(1u, 576u), cbMain_d_view, cbMain_d_at);
    open_cbv(list_word(0u, 3936u), cbTile_d_view, cbTile_d_at);
    open_cbv(list_word(1u, 544u), cbCam_d_view, cbCam_d_at);
    { uint e = list_word(1u, 96u); ByteAddressBuffer r = ResourceDescriptorHeap[min(e, NULL_SLOT)]; camBuf = r; camBuf_shift = view_shifts.Load(min(e, 2097151u) << 2u); }
    { uint e = list_word(0u, 896u); ByteAddressBuffer r = ResourceDescriptorHeap[min(e, NULL_SLOT)]; giBuf = r; giBuf_shift = view_shifts.Load(min(e, 2097151u) << 2u); }
    { uint e = list_word(0u, 992u); ByteAddressBuffer r = ResourceDescriptorHeap[min(e, NULL_SLOT)]; envBuf = r; envBuf_shift = view_shifts.Load(min(e, 2097151u) << 2u); }
    { uint e = list_word(0u, 736u); ByteAddressBuffer r = ResourceDescriptorHeap[min(e, NULL_SLOT)]; expBuf = r; expBuf_shift = view_shifts.Load(min(e, 2097151u) << 2u); }
    { uint e = list_word(0u, 1120u); ByteAddressBuffer r = ResourceDescriptorHeap[min(e, NULL_SLOT)]; probeBuf = r; probeBuf_shift = view_shifts.Load(min(e, 2097151u) << 2u); }
    { uint e = list_word(0u, 1056u); ByteAddressBuffer r = ResourceDescriptorHeap[min(e, NULL_SLOT)]; shBuf = r; shBuf_shift = view_shifts.Load(min(e, 2097151u) << 2u); }
    { Buffer<float4> r = ResourceDescriptorHeap[min(list_word(1u, 32u), NULL_SLOT)]; tileListBuf = r; }
    { Texture2D<float4> r = ResourceDescriptorHeap[min(list_word(0u, 2752u), NULL_SLOT)]; depthTex = r; }
    { Texture2D<uint4> r = ResourceDescriptorHeap[min(list_word(0u, 1792u), NULL_SLOT)]; tileMaskTex = r; }
    { Texture2D<float4> r = ResourceDescriptorHeap[min(list_word(0u, 3008u), NULL_SLOT)]; altDepthTex = r; }
    { Texture2D<float4> r = ResourceDescriptorHeap[min(list_word(1u, 160u), NULL_SLOT)]; gbufNormRoughTex = r; }
    { Texture2D<uint4> r = ResourceDescriptorHeap[min(list_word(0u, 1856u), NULL_SLOT)]; gbufMatTex = r; }
    { Buffer<float4> r = ResourceDescriptorHeap[min(list_word(0u, 1536u), NULL_SLOT)]; noiseBuf = r; }
    { Texture2D<float4> r = ResourceDescriptorHeap[min(list_word(0u, 1664u), NULL_SLOT)]; hfTexA = r; }
    { Texture2D<float4> r = ResourceDescriptorHeap[min(list_word(0u, 3424u), NULL_SLOT)]; hfTexB = r; }
    { Texture2D<float4> r = ResourceDescriptorHeap[min(list_word(0u, 3200u), NULL_SLOT)]; bentNormTex = r; }
    { Texture2D<float4> r = ResourceDescriptorHeap[min(list_word(0u, 2944u), NULL_SLOT)]; skyMapTex = r; }
    { Buffer<float4> r = ResourceDescriptorHeap[min(list_word(0u, 1472u), NULL_SLOT)]; probeAgeBuf = r; }
    { Texture2D<uint4> r = ResourceDescriptorHeap[min(list_word(1u, 256u), NULL_SLOT)]; giFlagsTex = r; }
    { Texture2D<float4> r = ResourceDescriptorHeap[min(list_word(0u, 2528u), NULL_SLOT)]; probeAtlasTex = r; }
    { Texture2D<float4> r = ResourceDescriptorHeap[min(list_word(1u, 320u), NULL_SLOT)]; gbufSpecNormTex = r; }
    { Buffer<float4> r = ResourceDescriptorHeap[min(list_word(1u, 0u), NULL_SLOT)]; probeColorBuf = r; }
    { RWTexture2D<float4> r = ResourceDescriptorHeap[min(list_word(1u, 352u), NULL_SLOT)]; uavTab1_352 = r; }
    { RWTexture2D<float4> r = ResourceDescriptorHeap[min(list_word(1u, 384u), NULL_SLOT)]; uavTab1_384 = r; }
    { RWTexture2D<float4> r = ResourceDescriptorHeap[min(list_word(1u, 416u), NULL_SLOT)]; uavTab1_416 = r; }
    { RWTexture2D<float4> r = ResourceDescriptorHeap[min(list_word(1u, 448u), NULL_SLOT)]; uavTab1_448 = r; }
    { RWTexture2D<float4> r = ResourceDescriptorHeap[min(list_word(1u, 480u), NULL_SLOT)]; uavTab1_480 = r; }
    { RWTexture2D<float4> r = ResourceDescriptorHeap[min(list_word(1u, 512u), NULL_SLOT)]; uavTab1_512 = r; }
}
#endif

SamplerState s0 : register(s0, space0);
SamplerState s1 : register(s1, space0);

static const uint RAW_MAX_OFFSET = 2147483584u;
static const uint BUF_MAX_INDEX  = 134217727u;

uint raw_off(uint base_off, uint off)
{
    uint sum = base_off + off;
    return min(select(sum < base_off, off, sum), RAW_MAX_OFFSET);
}

float pow_or_one(float x, float p) { return p == 0.0f ? 1.0f : exp2(p * log2(x)); }

float3 normalize_or_zero(float3 v) { float3 n = normalize(v); return select(dot(v, v) == 0.0f, float3(0.0f, 0.0f, 0.0f), n); }

float3 decode_oct24(float3 rgb)
{
    uint3 n8 = uint3(255.0f * rgb);
    uint n24 = n8.x | (n8.y << 8u) | (n8.z << 16u);
    float2 e = mad(0.000488400517f, float2(n24 & 4095u, (n24 >> 12u) & 4095u), -1.0f);
    float nz = 1.0f - abs(e.x) - abs(e.y);
    float t  = saturate(-nz);
    float2 xy = e + select(e >= 0.0f, -t, t);
    return normalize(float3(xy, nz));
}

float3 decode_norm8x3(uint w)
{
    float3 n = mad(0.00784313772f, float3(w & 255u, (w >> 8u) & 255u, (w >> 16u) & 255u), -1.0f);
    return normalize(n);
}

float3 reconstruct_ray(float2 ndc, float4 cam8, float4 cam24, float3 cam40)
{
    return float3(
        mad(cam8.z,  ndc.x, mad(cam8.w,  ndc.y, cam24.x)),
        mad(cam24.y, ndc.x, mad(cam24.z, ndc.y, cam24.w)),
        mad(cam40.x, ndc.x, mad(cam40.y, ndc.y, cam40.z)));
}

float hash24_to_unit(uint seed)
{
    uint h = seed & 16777215u;
    h = h * 12616645u + 1013904223u;
    h ^= (h >> 12u);
    h = (h & 16777215u) * 12616645u + 1289706101u;
    h ^= (h >> 12u);
    h = (h & 16777215u) * 12616645u + 1640531513u;
    h = (h & 16777215u) ^ (h >> 12u);
    return (float)h * 5.96046448e-08f;
}

[WaveSize(32)]
[numthreads(8, 4, 1)]
void main(uint3 gid : SV_GroupID, uint3 gtid : SV_GroupThreadID)
{
    open_views();
    const uint groupId = gid.x + ud[1].z;

    // 1. Load main CBV and resolve tile-dispatched pixel coordinate.
    uint4 cbMain496 = cbMain_d(31);
    const int   maxLayers        = asint(cbMain496.y);
    const uint  checkerboardMode = cbMain496.z;
    const float bentPowDefault   = asfloat(cbMain496.w);

    uint shiftAmt = select(checkerboardMode != 0u, 2u, 3u);
    uint maskAmt  = select(checkerboardMode != 0u, 2u, 6u);
    uint tileWord = WaveReadLaneFirst(asuint(tileListBuf[min(groupId >> shiftAmt, BUF_MAX_INDEX)].x));

    uint localX = ((groupId << 3u) & 8u) + gtid.x;
    uint localY = ((groupId & maskAmt) << 1u) + gtid.y;
    uint pixX   = (tileWord & 65535u) + localX;
    uint pixY   = (tileWord >> 16u) + select(checkerboardMode != 0u, ((tileWord + localX) & 1u) + (localY << 1u), localY);
    const uint2 pix = uint2(pixX, pixY);

    float4 screenParams = asfloat(cbMain_d(1));
    if (((float)pixX > screenParams.x - 1.0f) | ((float)pixY > screenParams.y - 1.0f))
    {
        return;
    }

    uint2 cbMain32zw = cbMain_d(2).zw;
    const uint frameIndex = cbMain32zw.x;
    const uint packFlag   = cbMain32zw.y;

    // 2. Depth == 0 or optional 16x16 tile skip mask -> unified early clear.
    float depth = depthTex.Load(int3(pix, 0)).x;

    bool doClear = (depth == 0.0f);
    if (!doClear)
    {
        uint2 tileEnable = cbTile_d(157).zw;
        if ((tileEnable.x != 0u) & (tileEnable.y != 0u))
        {
            doClear = (tileMaskTex.Load(int3(pix >> 4u, 0)).x != 0u);
        }
    }

    // Keep PSV0 declarations 100% identical to the pack's shader without executing dead diffuse loads.
    float4 diffZero = 0.0f;
    if (ud[1].z == 0x7f7f7f7fu)
    {
        diffZero.x = asfloat(envBuf.Load(envBuf_shift) + expBuf.Load(expBuf_shift) + shBuf.Load(shBuf_shift))
            + hfTexA.SampleLevel(s0, float2(0.0f, 0.0f), 0.0f).x
            + hfTexB.SampleLevel(s0, float2(0.0f, 0.0f), 0.0f).x
            + skyMapTex.SampleLevel(s1, float2(0.0f, 0.0f), 0.0f).x;
    }

    if (doClear)
    {
        if (packFlag != 0u)
        {
            uavTab1_480[pix] = diffZero;
        }
        else
        {
            uavTab1_448[pix] = diffZero;
        }
        return;
    }

    // 3. Load G-buffer, camera basis, and blue noise (heightfield tint skipped: diffuse GI is replaced by estimate_raise).
    const float2 uv = saturate((float2(pix) + 0.5f) * screenParams.zw);

    const uint camBias = camBuf_shift;
    float4 cam8  = asfloat(camBuf.Load4(camBias + 8u));
    float4 cam24 = asfloat(camBuf.Load4(camBias + 24u));
    float3 cam40 = asfloat(camBuf.Load3(camBias + 40u));
    float4 cam68 = asfloat(camBuf.Load4(camBias + 68u));

    float2 fullPixF = cam68.xy * uv;
    uint2  fullPix  = uint2(fullPixF);
    float2 fullNdc  = float2(
        mad(cam68.z + cam68.z, (float)fullPix.x + 0.5f, -1.0f),
        mad(-(cam68.w + cam68.w), (float)fullPix.y + 0.5f, 1.0f));
    float3 rayDir   = reconstruct_ray(fullNdc, cam8, cam24, cam40);
    float3 viewDir  = normalize(rayDir);

    bool useAltDepth = (cbMain_d(20).y & 1u) != 0u;
    float fullDepth = useAltDepth
        ? abs(altDepthTex.Load(int3(fullPix, 0)).x)
        : depthTex.Load(int3(fullPix, 0)).x;

    float linearZ    = cam8.x / ((cam8.y + 1.0f) - fullDepth);
    float invLinearZ = 1.0f / linearZ;
    float3 posRel    = rayDir * linearZ;

    float4 normRough = gbufNormRoughTex.Load(int3(pix, 0));
    float3 N = decode_oct24(normRough.xyz);
    float  roughLin = (float)(((uint)(255.0f * normRough.w)) & 127u) * 0.00787401572f;
    float  roughSq  = max(0.00100000005f, roughLin * roughLin);

    bool isFoliage = ((gbufMatTex.Load(int3(fullPix, 0)).y >> 3u) & 1u) != 0u;

    uint noiseIdx  = (pixX & 127u) | ((pixY << 7u) & 16256u) | ((frameIndex << 14u) & 114688u);
    uint noiseWord = asuint(noiseBuf[noiseIdx].x);
    float2 bnXY    = ((float2(noiseWord & 255u, (noiseWord >> 8u) & 255u) + 0.5f) * 0.00390625f) * 2.0f - 1.0f;
    uint   bnZBits = asuint(((float)((noiseWord >> 16u) & 255u) + 0.5f) * 0.00390625f);

    const uint giBias = giBuf_shift;
    uint3 gridMeta = giBuf.Load3(giBias + 1796u);
    const uint  gridW     = gridMeta.x;
    const uint  gridH     = gridMeta.y;
    const float cellSizeF = (float)gridMeta.z;

    float  jitterScale = asfloat(cbMain_d(6).z);
    float2 jitterDir   = bnXY * jitterScale;
    uint2  jitPix      = uint2(mad(cellSizeF, jitterDir, fullPixF));
    float2 jitNdc      = float2(
        mad(cam68.z + cam68.z, (float)jitPix.x + 0.5f, -1.0f),
        mad(-(cam68.w + cam68.w), (float)jitPix.y + 0.5f, 1.0f));
    float3 jitRay   = reconstruct_ray(jitNdc, cam8, cam24, cam40);
    float  jitDepth = useAltDepth
        ? abs(altDepthTex.Load(int3(jitPix, 0)).x)
        : depthTex.Load(int3(jitPix, 0)).x;
    float  jitZ     = cam8.x / ((cam8.y + 1.0f) - jitDepth);
    float3 jitPos   = jitRay * jitZ;

    float negPlaneD = -dot(posRel, N);
    float relPlaneD = abs(dot(jitPos, N) + negPlaneD) * invLinearZ;
    float jitAtten  = mad(exp2(-10000.0f * (relPlaneD * relPlaneD)), 0.75f, 0.25f);
    float2 gridPos  = mad(jitAtten, jitterDir, fullPixF / cellSizeF);

    // 4. Probe selection (no top-4 SH reservoir `exp2(log2(u)/w)` needed; exact `selectedProbe` & `noProbeFound`).
    const uint probeBase = probeBuf_shift;

    int   bestFallbackIdx   = -1;
    float bestFallbackScore = 0.0f;
    int   risIdx            = -1;
    float risWeightSum      = 0.0f;

    if (maxLayers > 0)
    {
        const int    maxGridX   = (int)gridW - 1;
        const int    maxGridY   = (int)gridH - 1;
        const uint   gridStride = gridW * gridH;
        const float2 gridSizeF  = float2((float)gridW, (float)gridH);
        const float  invSafeZ   = 1.0f / max(9.99999975e-06f, linearZ);
        const int    layerCap   = min(maxLayers, 4096);

        const int2   baseCell = int2(gridPos - 0.5f);
        const int2   curCell  = int2(gridPos);
        const float2 cellDiff = (0.5f - gridPos) + floor(gridPos);
        const int    stepX    = select(cellDiff.x < 0.0f, -1, select(cellDiff.x > 0.0f, 1, 0));
        const int    stepY    = select(cellDiff.y < 0.0f, -1, select(cellDiff.y > 0.0f, 1, 0));

        [loop]
        for (uint pass = 0u; pass < 6u; ++pass)
        {
            if ((pass >= 4u) & (risWeightSum != 0.0f))
            {
                break;
            }

            int cx = select(pass < 4u, baseCell.x + (int)(pass >> 1u), select(pass == 4u, curCell.x + stepX, curCell.x));
            int cy = select(pass < 4u, baseCell.y + (int)(pass & 1u),  select(pass == 4u, curCell.y,         curCell.y + stepY));
            uint cellIdx = (uint)clamp(cy, 0, maxGridY) * gridW + (uint)clamp(cx, 0, maxGridX);

            [loop]
            for (int layer = 0; layer < layerCap; ++layer)
            {
                uint probeIdx = (uint)layer * gridStride + cellIdx;
                uint3 pRaw = probeBuf.Load3(raw_off(probeBase, probeIdx * 12u));
                float pZ = asfloat(pRaw.y);
                if (pZ < 0.0f)
                {
                    break;
                }

                uint pWord0 = pRaw.x;
                float2 pUV  = (float2(pWord0 & 8191u, (pWord0 >> 13u) & 8191u) + 0.5f) * cam68.zw;
                float2 pNdc = float2(mad(pUV.x, 2.0f, -1.0f), mad(pUV.y, -2.0f, 1.0f));
                float3 pPos = reconstruct_ray(pNdc, cam8, cam24, cam40) * pZ;
                float3 pN   = decode_norm8x3(pRaw.z);

                float2 dGrid = mad(gridSizeF, pUV, -gridPos);
                float wSpatial = exp2(-2.88539004f * dot(dGrid, dGrid));
                float ndot     = max(0.0f, dot(pN, N));
                float pPlaneD  = abs(dot(pPos, N) + negPlaneD) * invLinearZ;
                float wPlane   = exp2(-500000.0f * (pPlaneD * pPlaneD));
                float absDz    = abs(pZ - linearZ);
                float wDepth   = saturate(mad(-1.33333337f, absDz * invSafeZ, 1.0f));
                float w        = ((ndot * ndot) * wSpatial) * wPlane * wDepth;

                float fbScore = max(0.5f, ndot) / (absDz + 1.0f);
                if (fbScore > bestFallbackScore)
                {
                    bestFallbackScore = fbScore;
                    bestFallbackIdx   = (int)probeIdx;
                }

                if (w > 0.0f)
                {
                    risWeightSum += w;
                    float u = hash24_to_unit(probeIdx + bnZBits);
                    if (u < (w / risWeightSum))
                    {
                        risIdx = (int)probeIdx;
                    }
                }

                if ((pWord0 & 0x80000000u) == 0u)
                {
                    break;
                }
            }
        }
    }

    const bool noProbeFound  = (risWeightSum == 0.0f);
    const int  selectedProbe = select(risIdx != -1, risIdx, bestFallbackIdx);

    // 5. 5-tap bent-normal cross filter for exact `bentDotN` (L2 SH basis & evaluation skipped).
    float3 bnR = mad(bentNormTex.Load(int3(pixX + 1u, pixY,      0)).xyz, 2.0f, -1.0f);
    float3 bnL = mad(bentNormTex.Load(int3(pixX - 1u, pixY,      0)).xyz, 2.0f, -1.0f);
    float3 bnD = mad(bentNormTex.Load(int3(pixX,      pixY + 1u, 0)).xyz, 2.0f, -1.0f);
    float3 bnU = mad(bentNormTex.Load(int3(pixX,      pixY - 1u, 0)).xyz, 2.0f, -1.0f);
    float3 bnC = mad(bentNormTex.Load(int3(pixX,      pixY,      0)).xyz, 2.0f, -1.0f);

    float wR = select(dot(bnR, N) > 0.0f, 0.800000012f, 0.0f);
    float wL = select(dot(bnL, N) > 0.0f, 0.800000012f, 0.0f);
    float wD = select(dot(bnD, N) > 0.0f, 0.800000012f, 0.0f);
    float wU = select(dot(bnU, N) > 0.0f, 0.800000012f, 0.0f);

    float invBnW   = 1.0f / (1.0f + wR + wL + wD + wU);
    float3 bnAvg   = (bnC + wR * bnR + wL * bnL + wD * bnD + wU * bnU) * invBnW;
    float bnLenAvg = (length(bnC) + wR * length(bnR) + wL * length(bnL) + wD * length(bnD) + wU * length(bnU)) * invBnW;
    float3 bentVec = normalize_or_zero(bnAvg) * bnLenAvg;
    float  bentLen = length(bentVec);

    float4 cbMain224 = asfloat(cbMain_d(14));
    float3 shDir = N;
    if (bentLen < 1.0f)
    {
        float camScale = asfloat(cbCam_d(5).y);
        float distT    = saturate(0.0500000007f * camScale * cam68.y * invLinearZ);
        float pExp     = lerp(cbMain224.x, select(isFoliage, cbMain224.y, bentPowDefault), distT);
        float aoFinal  = pow_or_one(bentLen, pExp);
        float aoWeight = asfloat(cbMain_d(13).w);
        float aoBlend  = mad(aoWeight, aoFinal - 1.0f, 1.0f);
        if (aoBlend > 0.0f)
        {
            float3 bentUnit = bentVec / aoFinal;
            shDir = normalize(lerp(bentUnit, N, aoBlend));
        }
    }

    // 6. Write zero diffuse GI (overwritten by `estimate_raise`) and exact probe metadata.
    if (packFlag != 0u)
    {
        uavTab1_480[pix] = diffZero;
    }
    else
    {
        uavTab1_448[pix] = diffZero;
    }

    const uint probeMetaIdx = min(asuint(selectedProbe), BUF_MAX_INDEX);
    uint  ageByte = asuint(probeAgeBuf[probeMetaIdx].y);
    float agePow  = asfloat(cbMain_d(8).x);
    float ageVal  = exp2(agePow * log2(mad(-0.00392156886f, (float)ageByte, 1.0f)));

    float bentDotN = saturate(1.17647052f * dot(shDir * bentLen, N));
    uint  metaWord = select(noProbeFound, 128u, 0u) | ((uint)(7.0f * bentDotN) << 4u) | (uint)(15.0f * ageVal);
    uavTab1_352[pix] = float4(asfloat(metaWord), 0.0f, 0.0f, 0.0f);

    // 7. Exact specular octahedral probe atlas lookups.
    uint giFlags = giFlagsTex.Load(int3(pix, 0)).y;
    const bool doSpec1   = (giFlags & 4u) != 0u;
    const bool doSpec2   = ((giFlags >> 3u) & 1u) != 0u;
    const bool isEvenPix = ((pixX | pixY) & 1u) == 0u;

    if (!doSpec1)
    {
        uavTab1_384[pix] = 0.0f;
    }

    uint3 selProbeRaw = 0u;
    if (doSpec1 | doSpec2 | isEvenPix)
    {
        selProbeRaw = probeBuf.Load3(raw_off(probeBase, asuint(selectedProbe) * 12u));
    }

    if (doSpec1 | doSpec2)
    {
        float2 invAtlasSize = asfloat(giBuf.Load2(giBias + 1812u));
        float  mipScale     = asfloat(cbMain_d(16).y);
        float3 pN           = decode_norm8x3(selProbeRaw.z);

        float s        = select(pN.z >= 0.0f, 1.0f, -1.0f);
        float invDenom = 1.0f / (pN.z + s);
        float a        = pN.y * invDenom;
        float b        = pN.x * invDenom;
        float ab       = a * pN.x;
        float3 basisX  = float3(mad(b, s * pN.x, -1.0f), s * ab, s * pN.x);
        float3 basisY  = float3(ab, mad(a, pN.y, -s), pN.y);
        float2 tileXY  = float2((float)((asuint(selectedProbe) << 3u) & 2040u), (float)((asuint(selectedProbe) >> 5u) & 134217720u));

        [loop]
        for (uint sp = 0u; sp < 2u; ++sp)
        {
            if (select(sp == 0u, !doSpec1, !doSpec2))
            {
                continue;
            }

            float3 surfN = N;
            float  rSq   = roughSq;
            if (sp == 0u)
            {
                float4 specNR = gbufSpecNormTex.Load(int3(pix, 0));
                surfN = decode_oct24(specNR.xyz);
                rSq   = max(0.00100000005f, specNR.w * specNR.w);
            }

            float3 R  = mad(surfN, -2.0f * dot(viewDir, surfN), viewDir);
            float  lx = dot(R, basisX);
            float  ly = dot(R, basisY);
            float  lz = dot(R, pN);

            float ax = abs(lx);
            float ay = abs(ly);
            float t  = min(ax, ay) / (max(ax, ay) + 5.42101086e-20f);
            float poly = mad(t, -0.0251390971f, 0.0419038832f);
            poly = mad(poly, t, 0.08817707f);
            poly = mad(poly, t, -0.247333735f);
            poly = mad(poly, t, 0.00615720171f);
            poly = mad(poly, t, 0.636226535f);
            float phi = select(ax < ay, mad(-poly, t, 0.999995947f), mad(poly, t, 4.06758545e-06f));

            float r  = sqrt(1.0f - abs(lz));
            float v  = r * phi;
            float u  = mad(r, -phi, r);
            float eu = asfloat(asuint(select(lz < 0.0f, 1.0f - v, u)) ^ (asuint(lx) & 0x80000000u));
            float ev = asfloat(asuint(select(lz < 0.0f, 1.0f - u, v)) ^ (asuint(ly) & 0x80000000u));
            float2 octUV = mad(float2(eu + ev, eu - ev), 0.5f, 0.5f);

            float mipF    = min(2.0f, log2(mad(8.0f, max(0.0f, mad(mipScale, rSq, -0.125f)), 1.0f)));
            float mip0    = min(3.0f, floor(mipF));
            float mip1    = min(3.0f, mip0 + 1.0f);
            float mipFrac = frac(mipF);

            float res0 = (float)(8u >> ((uint)mip0 & 31u));
            float2 uv0 = mad(8.0f * clamp(octUV * res0, 0.5f, res0 - 0.5f), 1.0f / res0, tileXY) * invAtlasSize;
            float3 s0rgb = probeAtlasTex.SampleLevel(s0, uv0, mip0).xyz;

            float res1 = (float)(8u >> ((uint)mip1 & 31u));
            float2 uv1 = mad(8.0f * clamp(octUV * res1, 0.5f, res1 - 0.5f), 1.0f / res1, tileXY) * invAtlasSize;
            float3 s1rgb = probeAtlasTex.SampleLevel(s0, uv1, mip1).xyz;

            float3 specRGB = lerp(s0rgb, s1rgb, mipFrac);
            if (sp == 0u)
            {
                float x     = min(10.0f, 0.0199999996f * linearZ);
                float exP   = exp2(1.44269502f * x);
                float exN   = exp2(-1.44269502f * x);
                float th    = saturate((exP - exN) / (exP + exN));
                float aoExp = max(cbMain224.z, cbMain224.w * (th * th));
                float aoScale = pow_or_one(saturate(bentDotN), aoExp);
                uavTab1_384[pix] = float4(specRGB * aoScale, 0.0f);
            }
            else
            {
                uavTab1_416[pix] = float4(specRGB, 0.0f);
            }
        }
    }

    // 8. Exact half-resolution 6-5-5 probe depth-offset output (even pixels only).
    if (isEvenPix)
    {
        float2 pNdc = float2(
            mad(cam68.z + cam68.z, (float)(selProbeRaw.x & 8191u) + 0.5f, -1.0f),
            mad(-(cam68.w + cam68.w), (float)((selProbeRaw.x >> 13u) & 8191u) + 0.5f, 1.0f));
        float pRayZ = mad(cam40.x, pNdc.x, mad(cam40.y, pNdc.y, cam40.z));
        float dz    = mad(-pRayZ, asfloat(selProbeRaw.y), posRel.z);

        float invRange = asfloat(cbTile_d(172).w);
        uint p16 = asuint(probeColorBuf[probeMetaIdx].x);

        float c0 = saturate((float)(p16 & 63u) * 0.0158730168f);
        float c1 = saturate((float)((p16 >> 6u) & 31u) * 0.0322580636f);
        float c2 = saturate((float)((p16 >> 11u) & 31u) * 0.0322580636f);
        c0 = saturate(mad(invRange, c0, dz) / invRange);

        uint packed16 = (uint)(63.0f * c0) | ((uint)(31.0f * c1) << 6u) | ((uint)(31.0f * c2) << 11u);
        uavTab1_512[pix >> 1u] = asfloat(packed16).xxxx;
    }
}
