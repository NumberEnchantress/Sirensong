# Sirensong icon: one set of shapes, drawn to SVG and rasterised here for previews.
#
# python make.py OUT writes the two drawings and preview PNGs to OUT; the
# small drawing is for 32 px and under. windows_ico.py imports render().
import math, numpy as np, sys
from PIL import Image
INK, GREEN, PURPLE = (0x0a,0x0d,0x0a), (0x0a,0xda,0x00), (0xae,0x5a,0xda)

def spiral(cx, cy, r, turns, n=160, phase=0.0):
    pts=[]
    for i in range(n+1):
        t=i/n; a=phase+t*turns*2*math.pi; rr=r*(0.12+0.88*t)
        pts.append((cx+rr*math.cos(a), cy+rr*math.sin(a)))
    return pts

def shapes(small):
    """List of (kind, params, colour) on a 128 square, back to front."""
    s=[("rrect",(0,0,128,128,28),INK)]
    band_w = 10 if small else 8
    s.append(("arc",(64,74,45,band_w,12,168),PURPLE))    # headband over the top
    s.append(("circle",(64,76,35),GREEN))                # face
    for x in (13,99):                                    # ear cups
        s.append(("rrect",(x,58,16,38,7),PURPLE))
    if small:
        for x in (47,81):
            s.append(("circle",(x,70,11),INK))
            s.append(("circle",(x,70,5.5),PURPLE))
        s.append(("arc",(64,84,12,6,210,330),INK))
    else:
        for x,ph in ((48,0.0),(80,math.pi)):
            s.append(("circle",(x,70,12),INK))
            s.append(("poly",(spiral(x,70,9.5,2.4,phase=ph),2.4),PURPLE))
        s.append(("arc",(64,84,12,4.5,210,330),INK))
    return s

def arc_pts(cx,cy,r,a0,a1,n=64):
    return [(cx+r*math.cos(math.radians(a0+(a1-a0)*i/n)), cy-r*math.sin(math.radians(a0+(a1-a0)*i/n))) for i in range(n+1)]

def svg(small):
    o=['<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 128 128">']
    hexc=lambda c:'#%02x%02x%02x'%c
    for k,p,c in shapes(small):
        if k=="rrect": x,y,w,h,r=p; o.append(f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{r}" fill="{hexc(c)}"/>')
        elif k=="circle": x,y,r=p; o.append(f'<circle cx="{x}" cy="{y}" r="{r}" fill="{hexc(c)}"/>')
        else:
            if k=="arc": cx,cy,r,w,a0,a1=p; pts=arc_pts(cx,cy,r,-a0+360,-a1+360) if False else arc_pts(cx,cy,r,a0,a1)
            else: pts,w=p
            d="M"+" L".join(f"{x:.2f} {y:.2f}" for x,y in pts)
            o.append(f'<path d="{d}" fill="none" stroke="{hexc(c)}" stroke-width="{w}" stroke-linecap="round" stroke-linejoin="round"/>')
    o.append('</svg>'); return "\n".join(o)+"\n"

def seg_dist(px,py,pts):
    d=np.full(px.shape,1e9)
    for (ax,ay),(bx,by) in zip(pts,pts[1:]):
        ex,ey=bx-ax,by-ay; L=ex*ex+ey*ey or 1e-9
        t=np.clip(((px-ax)*ex+(py-ay)*ey)/L,0,1)
        d=np.minimum(d,np.hypot(px-ax-ex*t,py-ay-ey*t))
    return d

def render(size, small, ss=4):
    n=size*ss; u=128.0/n
    ys,xs=np.mgrid[0:n,0:n]; px=(xs+0.5)*u; py=(ys+0.5)*u
    img=np.zeros((n,n,4))
    for k,p,c in shapes(small):
        if k=="rrect":
            x,y,w,h,r=p; qx=np.abs(px-(x+w/2))-(w/2-r); qy=np.abs(py-(y+h/2))-(h/2-r)
            m=(np.hypot(np.maximum(qx,0),np.maximum(qy,0))+np.minimum(np.maximum(qx,qy),0)-r)<=0
        elif k=="circle": x,y,r=p; m=np.hypot(px-x,py-y)<=r
        else:
            if k=="arc": cx,cy,r,w,a0,a1=p; pts=arc_pts(cx,cy,r,a0,a1)
            else: pts,w=p
            m=seg_dist(px,py,pts)<=w/2
        img[m,:3]=c; img[m,3]=255
    img=img.reshape(size,ss,size,ss,4).mean(axis=(1,3))
    return Image.fromarray(img.astype(np.uint8),"RGBA")

if __name__ == "__main__":
    OUT = sys.argv[1]
    open(f"{OUT}/sirensong.svg","w").write(svg(False))
    open(f"{OUT}/sirensong-small.svg","w").write(svg(True))
    sheet=Image.new("RGBA",(256+24+128+24+64+24+32+24+16+24, 256+48),(40,40,40,255))
    x=12
    for size in (256,128,64,32,16):
        im=render(size, size<=32); im.save(f"{OUT}/sirensong-{size}.png")
        sheet.alpha_composite(im,(x,24)); x+=size+24
    # the small ones blown up, pixel for pixel, to judge them
    big=Image.new("RGBA",(32*8+16*8+36, 32*8+24),(40,40,40,255))
    big.alpha_composite(render(32,True).resize((256,256),Image.NEAREST),(12,12))
    big.alpha_composite(render(16,True).resize((128,128),Image.NEAREST),(12+256+12,12))
    sheet.save(f"{OUT}/preview-sizes.png"); big.save(f"{OUT}/preview-small-zoomed.png")
    print("ok")
