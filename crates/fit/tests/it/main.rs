//! All integration tests of this crate in one program: linking one is much faster than one for each file, and takes less
//! disk space. A new file needs a `mod` line here. A file whose tests change something the whole process shares (the
//! current folder, environment variables) belongs in `tests/` itself, where Cargo makes it a program of its own.

mod documented_functions;
mod exact_data;
mod implicit_near_line;
mod independent_fits;
mod library_fits;
mod linear_edges;
mod multipeak_voigt;
mod odr_reference;
mod origin_bands;
mod origin_cases;
mod origin_fitcmp;
mod origin_fitmr;
mod origin_global;
mod origin_implicit;
mod origin_iterations;
mod origin_linear;
mod origin_nlsf;
mod origin_simplex;
mod origin_simulate;
mod origin_surface;
mod origin_weights_t705;
mod peak_shapes;
mod residuals;
mod rout_reference;
mod start_choice;
mod start_search;
mod start_values;
