/* vector-friendly loops and unrolled code; compilers may emit NEON */
typedef unsigned int u32;
typedef unsigned char u8;

void vadd4(int * restrict d, const int * restrict a, const int * restrict b, int n) {
    for (int i = 0; i < n; i++) d[i] = a[i] + b[i];
}

void vmul4(float * restrict d, const float * restrict a, const float * restrict b, int n) {
    for (int i = 0; i < n; i++) d[i] = a[i] * b[i];
}

int dot4(const int *a, const int *b, int n) {
    int s = 0;
    for (int i = 0; i < n; i++) s += a[i] * b[i];
    return s;
}

void xor_buf(u8 *d, const u8 *s, int n) {
    for (int i = 0; i < n; i++) d[i] ^= s[i];
}

void unrolled8(u32 *d, const u32 *a, const u32 *b) {
    d[0] = a[0] + b[0];
    d[1] = a[1] + b[1];
    d[2] = a[2] + b[2];
    d[3] = a[3] + b[3];
    d[4] = a[4] + b[4];
    d[5] = a[5] + b[5];
    d[6] = a[6] + b[6];
    d[7] = a[7] + b[7];
}

void scale(short *p, int n, short k) {
    for (int i = 0; i < n; i++) p[i] = (short)(p[i] * k);
}

int sad(const u8 *a, const u8 *b, int n) {
    int s = 0;
    for (int i = 0; i < n; i++) {
        int d = (int)a[i] - (int)b[i];
        s += d < 0 ? -d : d;
    }
    return s;
}
