// Build on macOS with clang. Query only the PID passed by the benchmark.
#include <libproc.h>
#include <mach/mach_time.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/resource.h>

int main(int argc, char **argv) {
    if (argc != 2) return 2;
    struct rusage_info_v6 sample = {0};
    if (proc_pid_rusage(atoi(argv[1]), RUSAGE_INFO_V6, (rusage_info_t *)&sample)) {
        perror("proc_pid_rusage");
        return 1;
    }
    mach_timebase_info_data_t scale;
    mach_timebase_info(&scale);
    double cpu = (sample.ri_user_time + sample.ri_system_time) * (double)scale.numer / scale.denom;
    printf("%.0f %llu %llu\n", cpu, sample.ri_phys_footprint, sample.ri_energy_nj);
    return 0;
}
