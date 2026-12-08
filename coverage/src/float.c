/* floating point: aarch64 gets scalar FP, armv7 gets softfp/VFP */
float fadd(float a, float b) { return a + b; }
float fmul(float a, float b) { return a * b; }
float fdiv(float a, float b) { return a / b; }
float fneg(float a) { return -a; }
double dadd(double a, double b) { return a + b; }
double dmul(double a, double b) { return a * b; }

float fma3(float a, float b, float c) { return a * b + c; }

int fcmp(float a, float b) { return a < b ? -1 : a > b ? 1 : 0; }

float fabs_f(float x) { return x < 0 ? -x : x; }

double to_double(int x) { return (double)x; }
int to_int(double x) { return (int)x; }
float to_float(long x) { return (float)x; }

double poly(double x) { return 3.0 * x * x + 2.0 * x + 1.0; }

float newton_sqrt(float x) {
    float g = x * 0.5f;
    for (int i = 0; i < 5; i++) g = 0.5f * (g + x / g);
    return g;
}

double sum_d(const double *p, int n) {
    double s = 0;
    for (int i = 0; i < n; i++) s += p[i];
    return s;
}

float clampf(float x, float lo, float hi) {
    if (x < lo) return lo;
    if (x > hi) return hi;
    return x;
}
