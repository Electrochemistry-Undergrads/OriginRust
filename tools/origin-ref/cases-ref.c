// Our own Origin C helper for the data-driven case files (cases/autobin.json). It calls the public library function
// that picks the automatic bin range and size, for one (n, min, max) per call, and returns one of the three results.
// Nothing here is copied from OriginLab code; it only calls a documented function.
#include <Origin.h>
#include <stats_utils.h>

static double round_part(double lo, double hi, int n, int which)
{
	double inc = 0;
	RoundBinningRange(&lo, &hi, n, LINEAR_SPACE, &inc);
	if (which == 0)
		return lo;
	if (which == 1)
		return hi;
	return inc;
}

double sheaf_round_first(double lo, double hi, int n)
{
	return round_part(lo, hi, n, 0);
}

double sheaf_round_last(double lo, double hi, int n)
{
	return round_part(lo, hi, n, 1);
}

double sheaf_round_size(double lo, double hi, int n)
{
	return round_part(lo, hi, n, 2);
}
