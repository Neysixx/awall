precision highp float;
uniform vec2 res,grid,cell,off;uniform float n,glow,still;uniform vec3 bg;uniform sampler2D C,A;
void main(){
 vec2 p=(vec2(gl_FragCoord.x,res.y-gl_FragCoord.y)-off)/cell,c=floor(p);
 vec4 s=texture2D(C,(c+.5)/grid);vec3 col=s.rgb*1.5;
 float g=floor(s.a*(n-1.)+.5);
 vec2 a=(vec2(mod(g,16.),floor(g/16.))+clamp(p-c,.01,.99))/16.;
 gl_FragColor=vec4(mix(bg+col*s.a*glow*(still>.5?.12:.55),col,texture2D(A,a).r),1.);
}
