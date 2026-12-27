from pathlib import Path
import sys

body = b"BT /F1 18 Tf 20 100 Td (Hello) Tj ET"
objects = [
    b"<< /Type /Catalog /Pages 2 0 R >>",
    b"<< /Type /Pages /Count 1 /Kids [3 0 R] >>",
    b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << /Font << /F1 4 0 R >> >> /Contents 5 0 R >>",
    b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
    b"<< /Length %d >>\nstream\n%s\nendstream" % (len(body),body)
]
pdf = b"%PDF-1.4\n"
xref = b"xref\n0 6\n0000000000 65535 f \n"
for i, obj in enumerate(objects, 1):
    xref += b"%010d 00000 n \n" % len(pdf)
    pdf += b"%d 0 obj\n%s\nendobj\n" % (i,obj)
Path(sys.argv[1], "sample.pdf").write_bytes(pdf+xref+b"trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n%d\n%%%%EOF\n" % len(pdf))
