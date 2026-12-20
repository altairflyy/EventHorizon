cbuffer Params : register(b0) { float4 p0; float4 p1; float4 p2; float4 p3; float4 pull; }
struct V { float4 pos : SV_POSITION; float2 uv : TEXCOORD0; };
V vs(uint id : SV_VertexID) { V o; float2 q=float2((id<<1)&2,id&2); o.uv=q*2-1; o.pos=float4(o.uv,0,1); return o; }
float hash(float n) { return frac(sin(n)*43758.5453); }
float noise(float2 x) { float2 i=floor(x), f=frac(x); f=f*f*(3-2*f); float n=i.x+i.y*157; return lerp(lerp(hash(n),hash(n+1),f.x),lerp(hash(n+157),hash(n+158),f.x),f.y); }
float flag(uint mask,uint bit) { return (mask & bit) != 0 ? 1.0 : 0.0; }
float gauss(float x){return exp(-x*x);}

// The projected disk and the lensed images share the same orbiting plasma.
// Fade fine filaments below a pixel instead of sampling a periodic grating.
float plasma(float radius,float2 dir,float spin,float detail) {
 float phase=spin/(.24+radius*radius)+radius*3;
 float sn,cs;sincos(phase,sn,cs);
 float2 p=float2(cs*dir.x-sn*dir.y,sn*dir.x+cs*dir.y);
 float broad=noise(p*2.7+radius*float2(13,1));
 float outVal=.32+.72*broad;
 if(detail>.001){
  float streak=noise(p*5+float2(45*radius+broad*2,0));
  outVal+=.58*(streak-.5)*detail;
  float fineGain=detail*saturate(p2.z);
  if(fineGain>.001){
   float fine=noise(p*11+float2(113*radius+streak*3,0));
   outVal+=.36*(fine-.5)*fineGain;
  }
 }
 return outVal;
}
float4 ps(V i) : SV_TARGET {
 float2 q=mul(float2x2(.992,-.126,.126,.992),i.uv);
 float time=p0.x, m=saturate(p0.y), hover=p0.z, burst=p0.w;
 uint flags=(uint)p2.w;
 float r=length(q),aa=max(length(ddx(q)),.001);
 float capture=pull.w, incoming=pull.z, force=max(incoming,capture);
 float h=.248+.032*m+.007*hover+.023*force;
 float spin=time*p1.y*.49;
 float2 dir=q/max(r,.0001);
 float bend=flag(flags,2)*p2.x*(1+m*.12+force*.23);
 float detail=saturate(.007/aa);
 float y=q.y+.038*exp(-q.x*q.x*7);
 float2 disk=float2(q.x,y*6.6);
 float d=length(disk);
 float beam=1-flag(flags,8)*.58*dir.x;
 float bandWeight=(1-smoothstep(.35,.97+.03*m,d))*exp(-abs(y)*8.5)*flag(flags,1);
 float band=0;
 if(bandWeight>.00001){
  float t=plasma(d,disk/max(d,.0001),spin,detail);
  band=bandWeight*t*t*2.25;
 }
 // The far side curves over the shadow. Compress its second image underneath.
 float radial=length(float2(q.x,q.y*(q.y<0?1.19:.86)));
 float u=(radial-h)/max(.02,.118*bend);
 float arcWeight=gauss((u-.56)*1.58)*saturate(bend)*(q.y<0?.58:1.55);
 float arc=0;
 if(arcWeight>.00001){
  float arcT=plasma(.29+u*.36,dir,spin,detail);
  arc=arcWeight*arcT*arcT;
 }
 float ring=gauss((r-h-.006)/max(.005,.62*aa))*flag(flags,4);
 float glow=(.14*exp(-abs(r-h)*9)+.21*exp(-abs(y)*20-r*1.9))*p1.w*flag(flags,16);
 float sparks=0;
 if(p1.z>0 && flag(flags,32)>0 && p2.z>.2){
 [unroll]for(int k=0;k<16;k++){
 float seed=k+1,theta=hash(seed)*6.283+spin*(.4+hash(seed+9));
 float orbit=lerp(.32,.85,hash(seed+17));float2 pos=float2(cos(theta)*orbit,sin(theta)*orbit*.24);
 sparks+=gauss(length(q-pos)/max(.004,aa*.55))*step(hash(seed+23),saturate(p1.z*(.5+.5*m)));
 }}
 float wave=burst<0?1+burst:burst;
 float flare=abs(burst)*gauss((r-(h+.54*wave))/.044)*(.2+noise(q*35+time))*flag(flags,64);
 float stream=0;
 if(force>.001){
 // Archimedean inflow, locked to the actual pointer direction. Keep the
 // starting point outside the horizon even when the pointer is at its centre.
 float2 anchor=length(pull.xy)>.045?normalize(pull.xy):float2(.8,.6);
 float polar=atan2(i.uv.y,i.uv.x)-atan2(anchor.y,anchor.x);
 float extent=lerp(.68,.92,saturate(length(pull.xy)));
 float gate=smoothstep(h,h+.05,r)*(1-smoothstep(extent-.05,extent+.02,r));
 if(gate>.00001){
  float travel=saturate((extent-r)/(extent-h));
  float advance=capture>0?1-capture:0;
  float head=polar-travel*(2.5+2.7*force+travel*1.7)-advance*2.;
  float width=max(.03,aa*1.65);
  float sAcc=0;
  [unroll]for(int j=0;j<3;j++){
  float a=head+.17*(j-1)*sin(travel*3.14);
  float offset=length(float2(sin(a),1-cos(a)))*r/width;
  float flow=frac(travel-time*1.38+j*.31);
  float knot=gauss((flow-.5)*9);
  sAcc+=gauss(offset)*(.17+1.7*knot)+.095*gauss(offset*.26);
  }
  float cutoff=lerp(1.,capture*(extent-h),step(.001,capture));
  stream=sAcc*gate*force*(1-smoothstep(cutoff,cutoff+.12,r-h));
 }
 stream+=gauss((r-h-.024)/max(aa,.015))*force*(.4+.22*cos(polar*3-time*8));
 }
 float heat=((band+arc)*beam*.86+glow+ring*1.42+sparks+flare+stream)*p1.x*(1+.16*hover+.24*force+.42*max(burst,0));
 float3 tint=max(p3.xyz,float3(.03,.03,.03));
 float3 color=1-exp(-heat*(tint*2+heat*heat*.36+m*.15));
 float visible=smoothstep(h-aa*.55,h+aa*.55,r);
 color*=visible;
 float alpha=max(1-visible,saturate(max(max(color.r,color.g),color.b)*1.55))*saturate(p2.y);
 if(p3.w>.5 && abs(r-.95)<aa) return float4(0,1,.7,1);
 return float4(color*p2.y,alpha)*(1-smoothstep(.94,1,r));
}
