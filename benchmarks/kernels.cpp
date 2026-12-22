#include <algorithm>
#include <chrono>
#include <cmath>
#include <cstdio>
#include <limits>
#include <numbers>
#include <utility>
#include <vector>

constexpr int radix_bits = 480;
const double radix = std::ldexp(1.0, radix_bits);
const double half_radix = std::ldexp(1.0, radix_bits / 2);

struct Sample {
    double value;
    double theta_derivative;
    double value_over_sine;
};

class Legendre {
public:
    Legendre(int degree, int order) : degree_(degree), order_(order) {
        seed_ = std::sqrt(0.25 / std::numbers::pi);
        for (int k = 1; k <= order; ++k) {
            seed_ *= std::sqrt((2.0 * k + 1.0) / (2.0 * k));
        }
        const double m = order;
        steps_.reserve(static_cast<std::size_t>(degree - order));
        for (int step = order + 1; step <= degree; ++step) {
            const double l = step;
            const double gap = (l - m) * (l + m);
            const double forward = std::sqrt((2.0 * l - 1.0) * (2.0 * l + 1.0) / gap);
            const double back =
                l - m < 1.5
                    ? 0.0
                    : std::sqrt((2.0 * l + 1.0) * (l - 1.0 - m) * (l - 1.0 + m) / ((2.0 * l - 3.0) * gap));
            steps_.emplace_back(forward, back);
        }
        const double l = degree;
        lowering_ = degree > order ? std::sqrt((2.0 * l + 1.0) / (2.0 * l - 1.0) * (l - m) * (l + m)) : 0.0;
    }

    Sample sample_at(double cosine, double sine) const {
        double current = 1.0;
        int exponent = 0;
        for (int k = 1; k < order_; ++k) {
            current *= sine;
            if (current < 1.0 / half_radix) {
                current *= radix;
                --exponent;
            }
        }
        current *= seed_;
        double previous = 0.0;
        const double shrink = 1.0 / radix;
        for (const auto& [forward, back] : steps_) {
            const double next = forward * cosine * current - back * previous;
            previous = current;
            current = next;
            if (exponent < 0 && std::abs(current) > half_radix) {
                current *= shrink;
                previous *= shrink;
                ++exponent;
            }
        }
        if (exponent < 0) {
            const double scale = exponent == -1 ? shrink : 0.0;
            current *= scale;
            previous *= scale;
        }
        return {current * sine, degree_ * cosine * current - lowering_ * previous, current};
    }

private:
    int degree_;
    int order_;
    double seed_;
    double lowering_;
    std::vector<std::pair<double, double>> steps_;
};

struct Row {
    explicit Row(std::size_t columns)
        : re(columns), im(columns), re_theta(columns), im_theta(columns), re_phi(columns), im_phi(columns) {}
    std::vector<double> re, im, re_theta, im_theta, re_phi, im_phi;
};

Row fill_row(const Legendre& legendre, int order, double cosine, double sine, const std::vector<double>& cosines,
             const std::vector<double>& sines) {
    const std::size_t columns = cosines.size();
    Row row(columns);
    const Sample sample = legendre.sample_at(cosine, sine);
    const double a = std::numbers::sqrt2;
    const double b = 0.0;
    const double q = order * sample.value_over_sine;
    double* __restrict value = row.re.data();
    double* __restrict theta = row.re_theta.data();
    double* __restrict phi = row.re_phi.data();
    const double* __restrict c = cosines.data();
    const double* __restrict s = sines.data();
    for (std::size_t j = 0; j < columns; ++j) {
        const double angular = a * c[j] + b * s[j];
        value[j] += sample.value * angular;
        theta[j] += sample.theta_derivative * angular;
        phi[j] += q * (b * c[j] - a * s[j]);
    }
    return row;
}

template <typename Work>
void report(const char* name, Work work) {
    double best = std::numeric_limits<double>::infinity();
    double checksum = 0.0;
    for (int run = 0; run < 15; ++run) {
        const auto start = std::chrono::steady_clock::now();
        checksum = work();
        const std::chrono::duration<double, std::milli> elapsed = std::chrono::steady_clock::now() - start;
        best = std::min(best, elapsed.count());
    }
    std::printf("%s,%.3f,%.9f\n", name, best, checksum);
}

int main() {
    std::vector<Legendre> functions;
    for (int m = 1; m <= 300; ++m) {
        functions.emplace_back(300, m);
    }
    report("legendre", [&] {
        double sum = 0.0;
        for (int i = 1; i < 200; ++i) {
            const double theta = std::numbers::pi * i / 200.0;
            const double cosine = std::cos(theta);
            const double sine = std::sin(theta);
            for (const Legendre& function : functions) {
                const Sample sample = function.sample_at(cosine, sine);
                sum += sample.value * sample.value + 1e-3 * sample.theta_derivative;
            }
        }
        return sum;
    });

    const Legendre legendre(100, 50);
    std::vector<double> cosines(800);
    std::vector<double> sines(800);
    for (int j = 0; j < 800; ++j) {
        const double angle = 2.0 * std::numbers::pi * ((j * 50) % 800) / 800.0;
        cosines[static_cast<std::size_t>(j)] = std::cos(angle);
        sines[static_cast<std::size_t>(j)] = std::sin(angle);
    }
    report("grid", [&] {
        double sum = 0.0;
        for (int i = 1; i < 1200; ++i) {
            const double theta = std::numbers::pi * i / 1200.0;
            const Row row = fill_row(legendre, 50, std::cos(theta), std::sin(theta), cosines, sines);
            sum += row.re[3] + 1e-3 * row.re_theta[5] + 1e-3 * row.re_phi[7];
        }
        return sum;
    });
}
