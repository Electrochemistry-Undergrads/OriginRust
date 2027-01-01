# Importing MATLAB MAT-files

T653. Origin 2016 has a Matlab filter (`Filters/Matlab.oif`, X-Function `ImpMatlab`, `*.mat`). Argos reads level 5
MAT-files (MATLAB 5 to 7.x, plain or compressed) through the ordinary import (`argos import FILE`, File > Import,
whose chooser lists `.mat` among the data files, drag and drop; `argos_io::matlab`), tried on `.mat` files and on
any file with the level 5 header; level 4 files are read too (section 1). The reading follows MathWorks' public MAT-file format; the workbook is the one
Origin 2016 gave files written by scipy's `savemat` (2026-12-04, hidden Origin through
`tools/origin-ref/run-labtalk-lines.ps1`, `impMatlab fname:=...`).

## 1. File

A 128-byte header: text starting `MATLAB` (116 bytes), a subsystem offset (8), version 0x0100 and `IM`
(little-endian) or `MI` (big-endian). Then data elements: a tag of type and byte count (or a small element of up to 4
bytes packed into the tag's upper half) and the data, padded to 8 bytes. A `miCOMPRESSED` (15) element is a zlib
stream holding one element; a `miMATRIX` (14) element holds the array flags (class in the low byte, 0x800 complex,
0x200 logical), the dimensions, the name and the real part, then the imaginary part when complex, column by column.
Numeric classes: double, single, int8 to uint64; char arrays hold UTF-8 or 16-bit codes.

Level 4 files (`save -v4`, Octave, scipy's `format='4'`; T653) have no header text. Each matrix is a 20-byte header of
five 4-byte integers (in the file's byte order, which the first one tells: read little-endian, a value outside 0 to
4052 means big-endian): the type `MOPTT` (M 0 little-endian or 1 big-endian, O 0, P the precision 0 double, 1 single,
2 int32, 3 int16, 4 uint16, 5 uint8, T 0 numbers, 1 text, 2 sparse), the rows, the columns, the imaginary flag and the
name's length with its NUL. Then the name, the real numbers column by column and, when the flag is 1, the imaginary
numbers (skipped, as level 5 complex arrays give their real part). Text is its character codes. A sparse matrix is a
k x 3 matrix of 1-based row, column and value triplets whose last row is (rows, columns, 0): it is laid out dense with
zeros. A file that ends inside a matrix, or inside the 20-byte header of the next one, keeps the matrices before it,
with a warning; a file whose only matrix is cut or refused gives that warning as its error. All the matrices of the
file together are limited to 50 million values and 100000 columns (Argos's choice, not measured): a matrix that would
pass the limit is not read, with a warning, so that a few hundred sparse matrices of a few dozen bytes cannot exhaust
memory. Argos reads the scipy-written files of this layout (checked against `scipy.io.loadmat`, not against Origin:
level 4 import in Origin is not measured).

## 2. Workbook

| | Origin 2016 (measured) | Argos |
|---|---|---|
| Book | a new book with the default name and no long name | the same |
| Sheet | one, named Sheet1 | the same |
| Variables | in file order; each matrix column a worksheet column named `<variable> <j>` (t 1 x 3 gave t 1, t 2, t 3 of one row; y 3 x 1 gave y 1 of three rows) | the same |
| Scalars | one column (s 1) | the same |
| Character arrays | the character codes ('abc' gave 97, 98, 99 in name 1..3) | the same |
| Complex | the real part (1+2i, 3-1i gave 1, 3) | the same |
| Integers | as numbers (int16, uint8) | the same |
| Designation | the first column of the sheet X, the others Y | the same |
| Compressed elements | read (b.mat was compressed) | the same |
| Structures | skipped (an empty book for Origin's own `Matdata_Struct.mat`); its "Import into Hierarchical Structure" option lists the structure and its fields and gives a sheet per field named `Data1.aa`, the field's shape (T695) | each field's arrays in the sheet, named as Origin's hierarchical import names the field (`Data1.aa 1`, nested `s.in.x 1`, structure arrays `arr(2).v 1`) |
| Sparse arrays | dense columns, the other cells 0 (`S 1`, `S 2`, `S 3` for a 2 x 3 sparse; measured T707) | the same |
| Cell arrays | skipped; the hierarchical import names each element by its index, `c(1,2)`, a sheet each (measured on scipy-written files, T701) | each element's arrays in the sheet, column-major, `c(1,1) 1`, `c(2,1) 1` ..., nested `nest(1,1)(1,1)`, in a structure `s.cc(1,3)`; a character element as character codes, as level 5 character arrays |

The import's header facts are the header text and the variables read.

## 3. Not done

- Objects and arrays of more than two dimensions (left out with a warning). Origin 2016 leaves them out too: on a
  scipy-written file with a 2 x 2 x 3 and a 3 x 1 x 2 array beside a column, its plain import gave the column alone and
  its hierarchical import did not even list them (measured T718).
- MATLAB 7.3: sparse and complex (compound) arrays (left out with a warning). Cell arrays (datasets of object
  references into `#refs#`) give their elements as `c(1,2) 1`, as Origin's hierarchical import names them (T707); the
  plain HDF5 import leaves reference datasets out with a warning. Structures (groups whose
  `MATLAB_class` is "struct") give their fields as `st.x 1`, as Origin's hierarchical import names them (T701; Origin
  lists 7.3 variables and fields in reverse name order, Argos in name order).
- Origin's import options.

## 4. MATLAB 7.3 files (T667)

A MATLAB 7.3 file keeps the 128-byte text header (`MATLAB 7.3 MAT-file ...`) in a 512-byte user block before HDF5,
read by `argos_io::hdf5::format` (T665). Each dataset of the root group is a variable whose `MATLAB_class` attribute
names its class; numeric classes, `logical` and `char` (UTF-16 codes) are read and laid out as section 2, in name order
(the order HDF5 keeps them). MATLAB stores an r x c array column by column as an HDF5 dataset of dimensions [c, r], so
column j is the j-th run of r values. Arrays marked `MATLAB_empty`, the `#refs#` group and arrays of more than two
dimensions are left out.

Measured on 2026-12-12 (T686, five hand-written 7.3 files, `re-workspace/scratch/t685-imports/matlab73`): Origin 2016's
`impMatlab` reads 7.3 files through its HDF5 library but by default imports **nothing** (an empty book). With
`options.bHierarchical:=1` it makes a book named after the file whose one sheet lists the variables (columns Variable,
Type, Dimension: `a  Double  2 * 3`), in reverse name order (y, t, s, a); with the system variable `@MVE=1` as well it
adds a sheet per variable, named after it, in the variable's own shape (a 2 x 3 array gives 2 rows of 3 columns, the
first X; a char array its text, "abc"). Argos imports the data of a 7.3 file the way Origin imports a level 5 file
(section 2), so a file reads the same whichever version MATLAB saved.

## Tests

- `crates/io/src/matlab.rs`: a row and a column as Origin laid them out, compressed integers, scalars, text and
  complex, big-endian with small elements, variables left out, refused files.
- `crates/cli/tests/it/import_matlab.rs`: `argos import` of a 2 x 2 matrix.
