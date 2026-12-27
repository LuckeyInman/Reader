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

import struct
import zipfile
import zlib

def png(width):
    def chunk(tag,data):
        return struct.pack(">I",len(data))+tag+data+struct.pack(">I",zlib.crc32(tag+data))
    header=struct.pack(">IIBBBBB", width,12,8,2,0,0,0)
    pixels=(b"\x00"+b"\x00\x40\xff"*width)*12
    return b"\x89PNG\r\n\x1a\n"+chunk(b"IHDR",header)+chunk(b"IDAT",zlib.compress(pixels))+chunk(b"IEND",b"")

with zipfile.ZipFile(Path(sys.argv[1],"sample.cbz"),"w") as comic:
    comic.writestr("10.png",png(10))
    comic.writestr("2.png",png(2))
