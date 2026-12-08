/* integer arithmetic, shifts, bit tricks, division, comparisons */
typedef unsigned int u32;
typedef int s32;
typedef unsigned long long u64;
typedef long long s64;

int add3(int a, int b, int c) { return a + b + c; }
int sub3(int a, int b, int c) { return a - b - c; }
u32 mul3(u32 a, u32 b, u32 c) { return a * b * c; }

u32 udiv(u32 a, u32 b) { return a / b; }
u32 umod(u32 a, u32 b) { return a % b; }
s32 sdiv(s32 a, s32 b) { return a / b; }
s32 smod(s32 a, s32 b) { return a % b; }
u64 udiv64(u64 a, u64 b) { return a / b; }

u32 shl(u32 a, unsigned n) { return a << n; }
u32 shr(u32 a, unsigned n) { return a >> n; }
s32 sar(s32 a, unsigned n) { return a >> n; }
u32 rotl(u32 x, unsigned n) { return (x << n) | (x >> (32 - n)); }
u32 rotr(u32 x, unsigned n) { return (x >> n) | (x << (32 - n)); }

u32 bitset(u32 x, unsigned b) { return x | (1u << b); }
u32 bitclear(u32 x, unsigned b) { return x & ~(1u << b); }
int bitget(u32 x, unsigned b) { return (x >> b) & 1; }

int abs_i(int x) { return x < 0 ? -x : x; }
int min_i(int a, int b) { return a < b ? a : b; }
int max_i(int a, int b) { return a > b ? a : b; }
u32 umin(u32 a, u32 b) { return a < b ? a : b; }

u32 popcount(u32 x) {
    u32 c = 0;
    while (x) { c += x & 1; x >>= 1; }
    return c;
}

u32 clz(u32 x) {
    u32 n = 0;
    if (!x) return 32;
    while (!(x & 0x80000000u)) { x <<= 1; n++; }
    return n;
}

u32 byteswap(u32 x) {
    return ((x & 0xff) << 24) | ((x & 0xff00) << 8) |
           ((x >> 8) & 0xff00) | ((x >> 24) & 0xff);
}

int cmp3(int a, int b) { return a < b ? -1 : a > b ? 1 : 0; }

s64 mulh(s64 a, s64 b) { return (s64)((unsigned long long)a * (unsigned long long)b); }

u32 mask_range(u32 x, unsigned lo, unsigned hi) {
    return (x >> lo) & ((1u << (hi - lo + 1)) - 1);
}
