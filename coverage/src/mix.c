/* hashing, checksums, widening/narrowing, saturating-ish math */
typedef unsigned char u8;
typedef unsigned short u16;
typedef unsigned int u32;
typedef unsigned long long u64;
typedef signed int s32;

u32 hash32(u32 x) {
    x ^= x >> 16;
    x *= 0x7feb352du;
    x ^= x >> 15;
    x *= 0x846ca68bu;
    x ^= x >> 16;
    return x;
}

u64 hash64(u64 x) {
    x ^= x >> 33;
    x *= 0xff51afd7ed558ccdULL;
    x ^= x >> 33;
    x *= 0xc4ceb9fe1a85ec53ULL;
    x ^= x >> 33;
    return x;
}

u32 crc32_byte(u32 crc, u8 b) {
    crc ^= b;
    for (int i = 0; i < 8; i++)
        crc = (crc >> 1) ^ (0xedb88320u & (0u - (crc & 1)));
    return crc;
}

u32 adler32(const u8 *p, int n) {
    u32 a = 1, b = 0;
    for (int i = 0; i < n; i++) { a = (a + p[i]) % 65521; b = (b + a) % 65521; }
    return (b << 16) | a;
}

u32 widen_add(u16 a, u16 b) { return (u32)a + (u32)b; }
s32 widen_mul(s16 a, s16 b) { return (s32)a * (s32)b; }
u16 narrow(u32 x) { return (u16)x; }
u8 narrow8(u32 x) { return (u8)x; }
s32 sext8(s32 x) { return (s32)(signed char)x; }
s32 sext16(s32 x) { return (s32)(short)x; }
u32 zext8(u32 x) { return x & 0xff; }
u32 zext16(u32 x) { return x & 0xffff; }

u32 sat_add(u32 a, u32 b) {
    u32 s = a + b;
    if (s < a) return 0xffffffffu;
    return s;
}

s32 clamp(s32 x, s32 lo, s32 hi) {
    if (x < lo) return lo;
    if (x > hi) return hi;
    return x;
}

u32 avg(u32 a, u32 b) { return (a + b) >> 1; }

u32 muladd(u32 a, u32 b, u32 c) { return a * b + c; }
u64 mulhi64(u64 a, u64 b) { return (u64)(((unsigned __int128)a * b) >> 64); }
u32 rotate7(u32 x) { return (x << 7) | (x >> 25); }
