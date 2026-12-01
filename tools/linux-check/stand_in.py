"""Stand-in C compiler, archiver and pkg-config for tools/linux-check/check.sh (T526-linux): writes the output file
it is asked for and nothing else; cargo check never links, so the content does not matter."""
import sys
args = sys.argv[1:]
out = None
if "-o" in args:
    out = args[args.index("-o") + 1]
elif args and args[0] in ("cq", "crs", "crus", "rcs", "cr", "s") and len(args) > 1:
    out = args[1]  # ar <flags> <archive> <members...>
if "-E" in args:
    sys.stdout.write("#define __GNUC__ 13\n")
if out:
    open(out, "ab").close()

# pkg-config stand-in: any module "exists" at a recent version with no flags.
if args and any(a.startswith("--") for a in args) and ("--modversion" in args or "--exists" in args or "--libs" in args or "--cflags" in args or "--print-variables" in args or "--variable" in " ".join(args)):
    if "--modversion" in args:
        sys.stdout.write("99.0.0\n")
    sys.exit(0)
