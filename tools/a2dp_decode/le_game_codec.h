/*
 * Game Mode (vendor codec, experimental): a decoder of the joint-stereo game
 * codec of LE Audio gaming dongles (Codec ID FF 0A00 0200), for
 * bluecaster_decode built with -DBLUECASTER_LE_GAME_CODEC=ON. A port of
 * app/src/crates/le-game-codec/src/decoder.rs (the same allocation and
 * synthesis table); see that crate's LEGAL.md for how the format was worked
 * out. 205-octet frames of five 41-byte blocks, 48 samples per channel each.
 *
 * namespace mono: the one-channel frames for earbuds of one channel each
 * (108 octets per 6.25 ms: three 36-byte blocks of 12 or 13 steps in turn, 8
 * samples a step), a port of that crate's mono.rs decoder.
 */
#pragma once

#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <cstring>
#include <vector>

namespace le_game_codec {

const int BLOCK_BYTES = 41;
const int BLOCK_SAMPLES = 48;
const int STEPS = 12;
const int STEP_BITS = 23;
const int CAP = 13;
const int OFF[4] = {-1, 1, 1, 2};
const int ORDER[8] = {0, 4, 1, 5, 2, 6, 3, 7};
const float PCM_SCALE = 4156.0f;

/* Synthesis (least squares on the analysis filters measured from the
 * the reference dongle, J = 24 blocks): output step m = sum over j of
 * v[m - j] . SYN[4j..4j + 4] */
static const float SYN[96][4] = {
    {-2.103499104e-06f, 2.765127677e-06f, -3.389747092e-06f, 4.136252248e-06f},
    {-5.303907003e-06f, 6.170243785e-06f, -6.815935884e-06f, 7.411309801e-06f},
    {-6.066262633e-06f, 8.200287833e-06f, -9.432235751e-06f, 1.036358399e-05f},
    {-7.067630163e-04f, 7.684397084e-04f, -8.320854094e-04f, 9.008095835e-04f},
    {-7.222155081e-06f, 9.259361337e-06f, -1.045033632e-05f, 1.116661111e-05f},
    {-1.687966876e-05f, 1.648665483e-05f, -1.688708367e-05f, 1.759090025e-05f},
    {-1.005106758e-06f, 2.313846396e-06f, -2.696399989e-06f, 2.898774781e-06f},
    {-1.274486307e-03f, 1.383271810e-03f, -1.497412130e-03f, 1.620979496e-03f},
    {-1.487608496e-05f, 1.618230073e-05f, -1.731757399e-05f, 1.864922824e-05f},
    {-1.668670383e-05f, 1.718064971e-05f, -1.822127188e-05f, 1.942757744e-05f},
    {-8.371883948e-06f, 1.032620541e-05f, -1.161812094e-05f, 1.284057983e-05f},
    {-1.868893691e-03f, 2.028667611e-03f, -2.195850148e-03f, 2.377308120e-03f},
    {-1.686616545e-05f, 1.902459469e-05f, -2.087664372e-05f, 2.282030151e-05f},
    {-1.987861511e-05f, 2.168084891e-05f, -2.345388571e-05f, 2.519392869e-05f},
    {-1.540634180e-05f, 1.613437081e-05f, -1.701117593e-05f, 1.820861237e-05f},
    {-2.643382005e-03f, 2.866129028e-03f, -3.101323899e-03f, 3.357743160e-03f},
    {-2.260716208e-05f, 2.401145861e-05f, -2.559695097e-05f, 2.744575771e-05f},
    {-2.637517191e-05f, 2.922281912e-05f, -3.195064427e-05f, 3.501162963e-05f},
    {-1.547858773e-05f, 1.684533921e-05f, -1.803005281e-05f, 1.951699764e-05f},
    {-3.672032300e-03f, 3.981910788e-03f, -4.307897652e-03f, 4.663880661e-03f},
    {-3.389880346e-05f, 3.587094761e-05f, -3.804934218e-05f, 4.070417535e-05f},
    {-3.781715100e-05f, 4.173479628e-05f, -4.515105942e-05f, 4.900907314e-05f},
    {-1.860931295e-05f, 1.976040081e-05f, -2.093532600e-05f, 2.247014078e-05f},
    {-5.068176452e-03f, 5.492925530e-03f, -5.940212549e-03f, 6.427379650e-03f},
    {-4.140712988e-05f, 4.689225181e-05f, -5.201840782e-05f, 5.716264048e-05f},
    {-4.421856641e-05f, 5.114502179e-05f, -5.646412142e-05f, 6.149199923e-05f},
    {-2.570640610e-05f, 2.892557276e-05f, -3.335237943e-05f, 3.749058281e-05f},
    {-6.948615023e-03f, 7.526925675e-03f, -8.136123537e-03f, 8.798014122e-03f},
    {-5.915928568e-05f, 6.529575552e-05f, -6.998540324e-05f, 7.489389088e-05f},
    {-6.975329821e-05f, 7.359843317e-05f, -7.717494055e-05f, 8.143865943e-05f},
    {-4.249988902e-05f, 4.449892150e-05f, -4.571223510e-05f, 4.688210565e-05f},
    {-9.474950100e-03f, 1.024579360e-02f, -1.106056255e-02f, 1.195572052e-02f},
    {-7.504998071e-05f, 8.115463190e-05f, -8.487762368e-05f, 8.827658162e-05f},
    {-8.767443964e-05f, 9.159475421e-05f, -9.621359276e-05f, 1.023213173e-04f},
    {-4.483174708e-05f, 4.542302894e-05f, -4.229790550e-05f, 3.680838684e-05f},
    {-1.285724269e-02f, 1.392536015e-02f, -1.506632872e-02f, 1.633090022e-02f},
    {-9.574670987e-05f, 1.098295738e-04f, -1.313233861e-04f, 1.526013757e-04f},
    {-1.143052356e-04f, 1.327951991e-04f, -1.603460754e-04f, 1.891255139e-04f},
    {-3.416198666e-05f, 3.954758192e-05f, -5.610092128e-05f, 7.147735614e-05f},
    {-1.763450637e-02f, 1.917075922e-02f, -2.083103119e-02f, 2.266854233e-02f},
    {-1.616965614e-04f, 1.388559596e-04f, -1.052391627e-04f, 8.889569608e-05f},
    {-2.086832591e-04f, 1.964330764e-04f, -1.698392944e-04f, 1.557091040e-04f},
    {-5.770631513e-05f, 8.916838274e-07f, 7.532548742e-05f, -1.169180761e-04f},
    {-2.453344752e-02f, 2.666785790e-02f, -2.887197094e-02f, 3.125552292e-02f},
    {-1.292396018e-04f, 2.562810333e-04f, -4.241309748e-04f, 5.841384140e-04f},
    {-2.079031653e-04f, 3.451470202e-04f, -5.217456714e-04f, 6.694611162e-04f},
    {3.601589308e-05f, 1.842608656e-04f, -4.937993878e-04f, 7.940222525e-04f},
    {-3.374565626e-02f, 3.680432875e-02f, -3.998832908e-02f, 4.311548540e-02f},
    {-6.321801833e-04f, 5.906191183e-04f, -4.603246178e-04f, 2.356792958e-04f},
    {-6.863609361e-04f, 5.660749511e-04f, -3.051462571e-04f, -1.358256685e-04f},
    {-8.843677614e-04f, 8.379700671e-04f, -6.148669953e-04f, 5.813217175e-04f},
    {-4.559855160e-02f, 4.802311344e-02f, -5.012496698e-02f, 5.258520065e-02f},
    {-2.655756751e-04f, 1.004858222e-04f, -6.635143687e-05f, 6.324011086e-04f},
    {-7.105185274e-05f, -2.390395692e-04f, 1.773411248e-04f, -5.845256821e-04f},
    {7.047469012e-05f, 3.547761216e-05f, 4.096379516e-05f, -8.502775350e-05f},
    {-5.460997227e-02f, 5.843680410e-02f, -6.305338856e-02f, 6.847769030e-02f},
    {3.492842171e-04f, -2.580213363e-04f, -1.867238069e-03f, -2.253104821e-03f},
    {-2.933907569e-04f, -1.938977155e-05f, -2.893730130e-03f, -6.242581730e-03f},
    {-5.421072143e-04f, -1.813177599e-04f, -1.706492746e-04f, 7.370937895e-03f},
    {-7.477959768e-02f, 8.300792764e-02f, -9.480073928e-02f, 1.099068815e-01f},
    {1.967334349e-03f, 1.069291258e-02f, 1.634306817e-02f, 6.310167053e-03f},
    {6.016822158e-03f, 2.176046377e-02f, 8.227434927e-03f, -4.826557922e-03f},
    {-7.359841088e-03f, -1.439001374e-02f, 2.315612795e-02f, -1.401576054e-03f},
    {-1.252638786e-01f, 1.361461122e-01f, -1.427868557e-01f, 1.559282822e-01f},
    {-2.556005954e-02f, -6.696918946e-02f, -8.793068295e-02f, -5.658602146e-02f},
    {2.441801255e-02f, 1.601530022e-03f, -1.323343826e-01f, -1.555526009e-01f},
    {1.728827552e-02f, -6.003687203e-02f, -2.937272673e-02f, 2.133807403e-01f},
    {-1.925309003e-01f, 2.611179849e-01f, -3.461660188e-01f, 4.069937846e-01f},
    {3.406470313e-02f, 1.545300286e-01f, 2.515390533e-01f, 2.813455762e-01f},
    {1.010783638e-01f, 3.152571725e-01f, 1.287867386e-01f, -2.041287623e-01f},
    {-1.601573158e-01f, -1.731556100e-01f, 3.262623291e-01f, -7.325663058e-02f},
    {-3.985982650e-01f, 3.033002763e-01f, -1.478445769e-01f, -8.843704881e-03f},
    {2.359627149e-01f, 1.470752427e-01f, 6.136134821e-02f, 1.127317477e-02f},
    {-2.235371321e-01f, -3.106865765e-03f, 9.250652651e-02f, 3.090174088e-02f},
    {-1.937523115e-01f, 1.479528030e-01f, 1.093167727e-02f, -3.594684490e-02f},
    {1.100087075e-01f, -1.331620299e-01f, 9.786401533e-02f, -4.535129299e-02f},
    {-4.000789894e-04f, 8.610279861e-03f, 1.763184524e-02f, 1.758221992e-02f},
    {-1.475419984e-03f, 1.765501651e-02f, 9.090440067e-03f, -1.256313867e-02f},
    {-1.621546987e-03f, -9.296402714e-03f, 2.436325118e-02f, -6.273371097e-03f},
    {9.182788976e-03f, 8.797910674e-04f, 5.464888094e-03f, -1.361611063e-02f},
    {1.087310895e-02f, 4.194341499e-03f, 6.152982143e-04f, -5.040079228e-05f},
    {-1.057995290e-02f, 8.872459775e-05f, 7.333828165e-04f, 5.233569581e-05f},
    {-7.684954426e-03f, 3.455369736e-03f, 3.275504973e-04f, 4.416147215e-04f},
    {1.599465352e-02f, -1.341182935e-02f, 9.854149210e-03f, -7.755678493e-03f},
    {9.245677483e-05f, 7.484469203e-05f, 2.342191725e-06f, -2.496295265e-04f},
    {-5.032206141e-06f, 4.896285746e-04f, -3.385848934e-04f, 4.635359994e-04f},
    {-7.542388481e-04f, 7.441162696e-05f, -1.609047842e-04f, 1.405302943e-04f},
    {6.305924001e-03f, -5.499592519e-03f, 4.190863272e-03f, -2.843713435e-03f},
    {3.071972113e-04f, 2.538253574e-04f, -3.641144344e-04f, 4.819771355e-04f},
    {-5.729014737e-04f, 3.105068997e-04f, -5.257214917e-04f, 6.418553943e-04f},
    {-2.289018997e-04f, 9.190915832e-05f, -3.522662542e-04f, 5.328347444e-04f},
    {1.663968567e-03f, -1.856028551e-04f, -1.101168719e-03f, 2.164562268e-03f},
    {-5.246048702e-04f, 4.914398333e-04f, -3.530109022e-04f, 1.967105021e-04f},
    {-6.642455263e-04f, 5.692148811e-04f, -4.217272013e-04f, 2.041514521e-04f},
    {-6.178901222e-04f, 5.932240240e-04f, -5.046069766e-04f, 3.159631259e-04f},
    {-2.435686599e-03f, 2.451349961e-03f, -1.889297619e-03f, 1.189128366e-03f},
};

inline int slice_level(int pool, const int need[8], const int maxb[8], int top) {
    int level = top + 1, acc = 0, prev = 0, cnt;
    for (;;) {
        cnt = 0;
        for (int i = 0; i < 8; i++)
            cnt += need[i] == level ? 2 : (need[i] > level && maxb[i] + level - 1 > need[i]) ? 1 : 0;
        acc += prev;
        if (cnt + acc >= pool || level <= -30) break;
        prev = cnt;
        level--;
    }
    acc += cnt;
    return acc == pool ? level - 2 : level - 1;
}

/* Field widths of a step for the 8 scale factors (A0..A3 B0..B3) */
inline void allocate(const uint8_t sf[8], int out[8]) {
    bool silent = true;
    for (int i = 0; i < 8; i++) silent &= sf[i] == 0;
    if (silent) {
        for (int i = 0; i < 8; i++) out[i] = i < 7 ? 3 : 2;
        return;
    }
    int need[8], maxb[8], top = -99;
    for (int i = 0; i < 8; i++) {
        need[i] = sf[i] ? (sf[i] - OFF[i % 4] + 1) >> 1 : -99;
        maxb[i] = sf[i] ? CAP : 0;
        top = std::max(top, need[i]);
    }
    int sl = slice_level(STEP_BITS, need, maxb, top);
    int tot = 0;
    for (int i = 0; i < 8; i++) {
        out[i] = maxb[i] > 0 && need[i] >= sl + 2 ? std::min(need[i] - sl, maxb[i]) : 0;
        tot += out[i];
    }
    for (int round = 0; round < 200 && tot < STEP_BITS; round++) {
        bool moved = false;
        for (int k = 0; k < 8; k++) {
            int i = ORDER[k];
            if (out[i] > 1 && maxb[i] > out[i]) { out[i]++; tot++; moved = true; }
            else if (out[i] == 0 && maxb[i] > 0 && need[i] >= sl && STEP_BITS - tot >= 2) { out[i] = 2; tot += 2; moved = true; }
            if (tot >= STEP_BITS) break;
        }
        if (!moved) break;
    }
    while (tot > STEP_BITS) {
        bool moved = false;
        for (int k = 7; k >= 0; k--) {
            int i = ORDER[k];
            if (out[i] > 2) { out[i]--; tot--; moved = true; }
            if (tot <= STEP_BITS) break;
        }
        if (!moved) break;
    }
    /* A band one bit above the slice takes 1 bit from the band before it */
    for (int i = 1; i < 8; i++)
        if (out[i] == 0 && maxb[i] > 0 && need[i] >= sl && out[i - 1] > 1) { out[i - 1]--; out[i] = 1; }
}

/* Subband values of a block: [step][L0..L3 R0..R3]; false without the sync word */
inline bool block_subbands(const uint8_t *b, float out[STEPS][8]) {
    memset(out, 0, sizeof(float) * STEPS * 8);
    if (b[0] != 0xEE || b[1] != 0x10) return false;
    auto take = [b](int pos, int w) {
        uint32_t v = 0;
        for (int p = pos; p < pos + w; p++) v = v << 1 | ((b[p >> 3] >> (7 - (p & 7))) & 1u);
        return v;
    };
    uint32_t flags = take(16, 4);
    uint8_t sf[8];
    bool silent = true;
    for (int i = 0; i < 8; i++) { sf[i] = (uint8_t)take(20 + 4 * i, 4); silent &= sf[i] == 0; }
    if (silent) return true;
    int widths[8];
    allocate(sf, widths);
    for (int st = 0; st < STEPS; st++) {
        int pos = 52 + STEP_BITS * st;
        float v[8] = {0};
        for (int i = 0; i < 8; i++) {
            int w = widths[i];
            if (w == 0 || sf[i] == 0) continue;
            float half = (float)(1u << (w - 1));
            v[i] = ((float)take(pos, w) - half + 1.0f) / half * (float)(1u << sf[i]);
            pos += w;
        }
        for (int k = 0; k < 4; k++) {
            float a = v[k], c = v[4 + k];
            bool ms = (flags >> (3 - k)) & 1u;
            out[st][k] = ms ? a + c : a;
            out[st][4 + k] = ms ? a - c : c;
        }
    }
    return true;
}

/* Streaming decoder: the synthesis history across frames */
struct Decoder {
    float hist[24][8] = {};

    /* Decodes `len` bytes of blocks into 48 samples per channel and block
     * (16-bit, clipped); returns the blocks without the sync word */
    int decode(const uint8_t *frame, size_t len, int16_t *left, int16_t *right) {
        int bad = 0;
        for (size_t b = 0; b + BLOCK_BYTES <= len; b += BLOCK_BYTES) {
            float steps[STEPS][8];
            if (!block_subbands(frame + b, steps)) bad++;
            for (int st = 0; st < STEPS; st++) {
                memmove(hist[0], hist[1], sizeof(float) * 23 * 8);
                memcpy(hist[23], steps[st], sizeof(float) * 8);
                float o[2][4] = {};
                for (int j = 0; j < 24; j++)
                    for (int band = 0; band < 4; band++)
                        for (int k = 0; k < 4; k++) {
                            o[0][k] += hist[23 - j][band] * SYN[4 * j + band][k];
                            o[1][k] += hist[23 - j][4 + band] * SYN[4 * j + band][k];
                        }
                for (int k = 0; k < 4; k++) {
                    auto pcm = [](float x) {
                        float s = x / PCM_SCALE * 32767.0f;
                        return (int16_t)std::max(-32768.0f, std::min(32767.0f, s + (s < 0 ? -0.5f : 0.5f)));
                    };
                    *left++ = pcm(o[0][k]);
                    *right++ = pcm(o[1][k]);
                }
            }
        }
        return bad;
    }
};

namespace mono {

const int BLOCK_BYTES = 36;
const int FRAME_BYTES = 108;
/* Samples a frame covers on average (288 and 312 in turn) */
const int FRAME_SAMPLES = 300;
const int BANDS = 8;
const int TAPS = 128;
const float GAIN = 172.0f;
const int OFF[BANDS] = {-3, 1, 1, 1, 1, 1, 2, 3};
const int CAP = 16;

/* PROTO, FRONTEND and DCT: from the aptx-adaptive crate's tables,
 * Copyright (c) 2026 Prateek Mittal (AKS-Logic), MIT licence (see
 * app/src/crates/aptx-adaptive/LICENSE) */

/* The prototype of the 8-band cosine-modulated filter bank (128 taps) */
static const int32_t PROTO[TAPS] = {
    25743, 16212, 58634, 172606, -237613, -137987, -17161, -49777,
    -270220, -333917, -174505, -222375, -306126, -410676, -353456, -522492,
    385152, 284853, 263198, 193456, 36660, -288679, -704658, -1547597,
    -2346437, -3296165, -4704533, -6288511, -8266559, -10087236, -11792264, -12964578,
    13460406, 12905146, 10747750, 6756165, 618678, -7799605, -18425671, -31031210,
    -45057512, -59704379, -73943587, -86427484, -95597641, -99834347, -97422102, -86745540,
    66418803, 35376872, -7030774, -60866567, -125600473, -200043418, -282360823, -370140784,
    -460456299, -550037577, -635416540, -713112759, -779838882, -832685635, -869303484, -888037318,
    888037318, 869303484, 832685635, 779838882, 713112759, 635416540, 550037577, 460456299,
    370140784, 282360823, 200043418, 125600473, 60866567, 7030774, -35376872, -66418803,
    86745540, 97422102, 99834347, 95597641, 86427484, 73943587, 59704379, 45057512,
    31031210, 18425671, 7799605, -618678, -6756165, -10747750, -12905146, -13460406,
    12964578, 11792264, 10087236, 8266559, 6288511, 4704533, 3296165, 2346437,
    1547597, 704658, 288679, -36660, -193456, -263198, -284853, -385152,
    522492, 353456, 410676, 306126, 222375, 174505, 333917, 270220,
    49777, 17161, 137987, 237613, -172606, -58634, -16212, -25743,
};

/* The bank's input butterflies: add pair, sub pair, diff output and
 * constant, sum output and constant (Q31) */
struct Butterfly {
    int add[2], sub[2], diff_out;
    int64_t diff_const;
    int sum_out;
    int64_t sum_const;
};
static const Butterfly FRONTEND[4] = {
    {{8, 15}, {7, 0}, 4, 297678104LL, 0, 3022376512LL},
    {{9, 14}, {6, 1}, 3, 881594710LL, 7, 2906228278LL},
    {{10, 13}, {5, 2}, 5, 1431632125LL, 1, 2678395321LL},
    {{11, 12}, {4, 3}, 2, 1926652721LL, 6, 2347633133LL},
};
/* The bank's DCT constants K1..K7 (Q31) */
static const int64_t DCT[7] = {2106220352LL, 1193077992LL, -1785567394LL, -418953274LL,
                               1984016189LL, -821806411LL, 1518500251LL};

/* One block of the bank on its history (hist[0] newest), in float */
inline void bank_block(const double hist[TAPS], double y[BANDS]) {
    auto q31 = [](int64_t v) { return (double)v / 2147483648.0; };
    double u[16];
    for (int i = 0; i < 16; i++) {
        double s = 0;
        for (int m = i; m < TAPS; m += 16) s += (double)PROTO[m] * hist[m];
        u[i] = -s / 67108864.0;
    }
    double o[BANDS] = {0};
    for (const Butterfly &f : FRONTEND) {
        double pos = u[f.add[0]] + u[f.add[1]];
        double neg = u[f.sub[0]] - u[f.sub[1]];
        o[f.diff_out] = (pos - neg) * q31(f.diff_const);
        o[f.sum_out] = (pos + neg) * q31(f.sum_const);
    }
    double k1 = q31(DCT[0]), k2 = q31(DCT[1]), k3 = q31(DCT[2]), k4 = q31(DCT[3]);
    double k5 = q31(DCT[4]), k6 = q31(DCT[5]), k7 = q31(DCT[6]);
    double s04 = o[0] + o[4], s26 = o[2] + o[6], s15 = o[1] + o[5], s37 = o[3] + o[7];
    double a = (o[0] - o[4]) * k1, b = (o[1] - o[5]) * k2, c = (o[3] - o[7]) * k3, d = (o[2] - o[6]) * k4;
    double ad = a + d, bc = b + c, s0 = s04 + s26, s1 = s15 + s37;
    double y0 = s0 + s1, y1 = ad + bc;
    double g = (s04 - s26) * k5, h = (s15 - s37) * k6;
    double y2 = g + h, y4 = (s0 - s1) * k7;
    double e = (a - d) * k5, f = (b - c) * k6;
    double ef = e + f;
    double y3 = ef + (ef - y1);
    double i = (ad - bc) * k7;
    double y5 = i + (i - y3);
    double l = (g - h) * k7;
    double y6 = l + (l - y2);
    double j = (e - f) * k7;
    double t = j + (j - ef);
    double y7 = t + (t - y5);
    double v[BANDS] = {y0 / 2.0, y1, y2, y3, y4, y5, y6, y7};
    for (int k = 1; k < BANDS; k++) v[k] -= v[k - 1];
    for (int k = 0; k < BANDS; k++) y[k] = v[k];
}

/* The bank's impulse responses: a step's band k = sum over t of
 * bank[k][t] * x[newest - t] */
struct Bank {
    float g[BANDS][TAPS];
    Bank() {
        for (int t = 0; t < TAPS; t++) {
            double hist[TAPS] = {0};
            hist[t] = 1.0;
            double y[BANDS];
            bank_block(hist, y);
            for (int k = 0; k < BANDS; k++) g[k][t] = (float)y[k];
        }
    }
};

inline const Bank &bank() {
    static const Bank b;
    return b;
}

/* Steps of a block and bits of a step for a block's parity */
inline void shape(bool lng, int &steps, int &step_bits) {
    steps = lng ? 13 : 12;
    step_bits = lng ? 18 : 20;
}

inline int slice_level(int pool, const int need[BANDS], int top) {
    int level = top + 1;
    if (top <= -12) return pool == 0 ? level - 1 : level;
    int acc = 0, prev = 0, cnt;
    for (;;) {
        cnt = 0;
        for (int i = 0; i < BANDS; i++)
            cnt += need[i] == level ? 2 : (need[i] > level && CAP + level - 1 > need[i]) ? 1 : 0;
        acc += prev;
        if (cnt + acc >= pool || level <= -10) break;
        prev = cnt;
        level--;
    }
    acc += cnt;
    return acc == pool ? level - 2 : level - 1;
}

/* Field widths of a step for the 8 scale factors; lng: a block of 13 steps */
inline void allocate(const uint8_t sf[BANDS], bool lng, int out[BANDS]) {
    bool silent = true;
    for (int i = 0; i < BANDS; i++) silent &= sf[i] == 0;
    if (silent) {
        static const int SHORT[BANDS] = {3, 3, 3, 3, 2, 2, 2, 2}, LONG[BANDS] = {3, 3, 2, 2, 2, 2, 2, 2};
        for (int i = 0; i < BANDS; i++) out[i] = lng ? LONG[i] : SHORT[i];
        return;
    }
    int steps, pool;
    shape(lng, steps, pool);
    int need[BANDS], top = 0;
    for (int i = 0; i < BANDS; i++) {
        int d = (int)sf[i] - OFF[i];
        need[i] = sf[i] == 0 ? -5 : d >= 1 ? (d + 1) >> 1 : d;
        top = std::max(top, need[i]);
    }
    int sl = slice_level(pool, need, top);
    int tot = 0;
    for (int i = 0; i < BANDS; i++) {
        out[i] = need[i] >= sl + 2 ? std::min(need[i] - sl, CAP) : 0;
        tot += out[i];
    }
    /* Fill: a band already in gets a bit, one just under the slice two */
    if (tot < pool)
        for (int i = 0; i < BANDS; i++) {
            if (out[i] > 1 && CAP > out[i]) { out[i]++; tot++; }
            else if (need[i] == sl + 1 && pool > tot + 1) { out[i] = 2; tot += 2; }
            if (tot >= pool) break;
        }
    /* Then round robin, bands without bits taking two (zero codes) */
    if (tot < pool)
        for (int n = 0; n < 32; n++) {
            int i = n % BANDS;
            if (out[i] > 1 && CAP > out[i]) { out[i]++; tot++; }
            else if (out[i] == 0) { out[i] = 2; tot += 2; }
            if (tot >= pool) break;
        }
    if (tot > pool)
        for (int i = BANDS - 1; i >= 0; i--) {
            if (out[i] > 2) { out[i]--; tot--; }
            if (tot <= pool) break;
        }
}

/* The band values of one block: [step][band] and the step count; 0 steps
 * without the sync byte */
inline int block_subbands(const uint8_t *b, float out[13][BANDS]) {
    memset(out, 0, sizeof(float) * 13 * BANDS);
    if (b[0] != 0xEE || (b[1] & 0xFE) != 0x04) return 0;
    auto take = [b](int pos, int w) {
        uint32_t v = 0;
        for (int p = pos; p < pos + w; p++) v = v << 1 | ((b[p >> 3] >> (7 - (p & 7))) & 1u);
        return v;
    };
    bool lng = (b[1] & 1) != 0;
    int steps, step_bits;
    shape(lng, steps, step_bits);
    uint8_t sf[BANDS];
    for (int i = 0; i < BANDS; i++) sf[i] = (uint8_t)take(16 + 4 * i, 4);
    int widths[BANDS];
    allocate(sf, lng, widths);
    for (int s = 0; s < steps; s++) {
        int pos = 48 + step_bits * s;
        for (int k = 0; k < BANDS; k++) {
            int w = widths[k];
            if (w == 0) continue;
            if (sf[k] > 0) {
                float half = (float)(1u << (w - 1));
                out[s][k] = ((float)take(pos, w) - half + 1.0f) / half * (float)(1u << sf[k]);
            }
            pos += w;
        }
    }
    return steps;
}

/* Streaming decoder of one channel's frames */
struct Decoder {
    /* Output being summed: the 128 samples up to the newest step's */
    float acc[TAPS] = {};

    /* Decodes `len` bytes of blocks and appends their samples (16-bit,
     * clipped; 288 or 312 a frame, 128 samples of delay) to `out`; a block
     * without the sync byte decodes as 12 silent steps. Returns the count
     * of such blocks. */
    int decode(const uint8_t *frame, size_t len, std::vector<int16_t> &out) {
        const Bank &g = bank();
        int bad = 0;
        for (size_t b = 0; b + BLOCK_BYTES <= len; b += BLOCK_BYTES) {
            float v[13][BANDS];
            int steps = block_subbands(frame + b, v);
            if (steps == 0) { bad++; steps = 12; }
            for (int s = 0; s < steps; s++) {
                for (int i = 0; i < 8; i++) {
                    float x = acc[i] * 32767.0f;
                    out.push_back((int16_t)std::max(-32768.0f, std::min(32767.0f, x + (x < 0 ? -0.5f : 0.5f))));
                }
                memmove(acc, acc + 8, sizeof(float) * (TAPS - 8));
                memset(acc + TAPS - 8, 0, sizeof(float) * 8);
                /* the bank is orthogonal: synthesis = its transpose / 1024 */
                for (int t = 0; t < TAPS; t++) {
                    float sum = 0;
                    for (int k = 0; k < BANDS; k++) sum += v[s][k] * g.g[k][t];
                    acc[TAPS - 1 - t] += sum / (GAIN * 1024.0f);
                }
            }
        }
        return bad;
    }
};

}  // namespace mono

}  // namespace le_game_codec
