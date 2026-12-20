cbuffer Params : register(b0) { float4 p0; float4 p1; float4 p2; float4 p3; }
struct V { float4 pos : SV_POSITION; float2 uv : TEXCOORD0; };
V vs(uint id : SV_VertexID) { V o; float2 q=float2((id<<1)&2,id&2); o.uv=q*2-1; o.pos=float4(o.uv,0,1); return o; }
float hash(float n) { return frac(sin(n)*43758.5453); }
float noise(float2 x) { float2 i=floor(x), f=frac(x); f=f*f*(3-2*f); float n=i.x+i.y*157; return lerp(lerp(hash(n),hash(n+1),f.x),lerp(hash(n+157),hash(n+158),f.x),f.y); }
float flag(uint mask,uint bit) { return (mask & bit) != 0 ? 1.0 : 0.0; }
float gauss(float x){return exp(-x*x);}
float4 ps(V i) : SV_TARGET {
 float2 q=i.uv;  q=mul(float2x2(.993,-.118,.118,.993),q);
 float time=p0.x, m=saturate(p0.y), hover=p0.z, burst=p0.w;
 uint flags=(uint)p2.w;
 float r=length(q),aa=max(fwidth(r),.001),h=.236+.035*m+.009*hover;
 float spin=time*p1.y*(.7+m*.5);
 float bend=flag(flags,2)*p2.x*(1+m*.12+hover*.18);
 float y=q.y+.036*exp(-q.x*q.x*7);
 float d=length(float2(q.x,y*6.2));
 float a=atan2(y*6.2,q.x);
 float flow=spin/(.25+d*d);
 float2 uv=float2(cos(a+flow),sin(a+flow))*2;
 float t=noise(uv+d*float2(35,0))*.55+noise(uv*3+d*float2(68,1))*.45;
 if(p2.z>.8) t=lerp(t,noise(uv*6+d*float2(125,2)),.24);
 float lines=.66+.34*sin(182*d+5*t)*saturate(.014/max(fwidth(d),.001));
 float band=smoothstep(h*.94,h*1.35,d)*(1-smoothstep(.38,.93+.06*m,d));
 band*=exp(-abs(y)*8)*(.45+1.55*t)*lines*flag(flags,1);
 float beaming=1+flag(flags,8)*(-.57*q.x/max(r,.01));
 // Secondary images of the far disk have unequal apparent inclinations.
 float radial=length(float2(q.x,q.y*(q.y<0?1.27:.89)));
 float u=(radial-h)/max(.016,.11*bend);
 float arcT=noise(float2(u*19,spin+q.x*6));
 float arc=gauss((u-.58)*1.48)*(.22+.78*arcT)*(.74+.26*sin(56*u+arcT*5)*saturate(.05/max(fwidth(u),.001)));
 arc*=saturate(bend)*(q.y<0?.45:1.05);
 float ring=gauss((r-h-.006)/max(.006,aa)) * flag(flags,4);
 float glow=(.17*exp(-abs(r-h)*8)+.20*exp(-abs(y)*17-r*2))*p1.w*flag(flags,16);
 float sparks=0;
 if(p1.z>0 && flag(flags,32)>0 && p2.z>.2){
 [unroll]for(int k=0;k<16;k++){
 float seed=k+1,theta=hash(seed)*6.283+spin*(.4+hash(seed+9));
 float orbit=lerp(.32,.85,hash(seed+17));float2 pos=float2(cos(theta)*orbit,sin(theta)*orbit*.24);
 sparks+=gauss(length(q-pos)/max(.004,aa*.55))*step(hash(seed+23),saturate(p1.z*(.5+.5*m)));
 }}
 float wave=burst<0?1+burst:burst;
 float flare=abs(burst)*gauss((r-(h+.54*wave))/.044)*(.2+noise(q*35+time))*flag(flags,64);
 float heat=((band+arc)*beaming+glow+ring*1.42+sparks+flare)*p1.x*(1+.45*hover+.45*max(burst,0));
 float3 tint=max(p3.xyz,float3(.03,.03,.03));
 float3 color=1-exp(-heat*(tint*2+heat*heat*.65+m*.15));
 float visible=smoothstep(h-aa,h+aa,r);
 // A small folded page contracts radially on incoming drag.
 float2 page=abs((q-float2(.54-.27*hover,.26-.14*hover))*float2(1+hover,1));
 float icon=step(1.5,p3.w)*hover*(1-smoothstep(.048,.052,max(page.x,page.y*.75)));
 color=lerp(color,1,icon)*visible;
 float alpha=max(1-visible,saturate(max(max(color.r,color.g),color.b)*1.55))*saturate(p2.y);
 if(frac(p3.w*.5)>.1 && abs(r-.95)<aa) return float4(0,1,.7,1);
 return float4(color*p2.y,alpha)*(1-smoothstep(.94,1,r));
}
