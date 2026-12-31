in vec3 point,n,tint;
in vec2 uv;
in float mat;
in vec4 shadow;
uniform vec3 car,heading,resolution;
uniform float viewportX;
uniform sampler2DShadow depthTex;
uniform sampler2D paving,grain,meadow,rocks;
out vec4 outputColor;
float shade(float nd){
    vec3 proj=shadow.xyz*.5+.5;
    float edge=max(abs(proj.x-.5),abs(proj.y-.5));
    if(edge>.499||proj.z>1.||proj.z<0.)return 1.;
    float s=0.;
    float z=proj.z-.000095-.00041*(1.-nd);
    for(int i=-1;i<=1;i++)for(int j=-1;j<=1;j++)
        s+=texture(depthTex,vec3(proj.xy+vec2(i,j)*1.15/3072.,z));
    return mix(s/9.,1.,smoothstep(.393,.497,edge));
}
float segd(vec2 p,vec2 a,vec2 b){
    vec2 pa=p-a,ba=b-a;
    float t=clamp(dot(pa,ba)/max(dot(ba,ba),1e-6),0.,1.);
    return length(pa-ba*t);
}
// Window content in metres across one pane: reflections, blinds, curtains,
// room silhouettes, warm interior lights at night and a few TV flickers.
vec3 windowPane(vec2 wp,vec2 ws,float seed,float shop,vec3 tint,out vec3 inside){
    vec2 q=clamp(wp/ws,0.,1.);
    float n1=noise(q*vec2(3.2,2.1)+seed*17.3);
    float n2=noise(q*vec2(9.,7.)+seed*5.1);
    float h1=hash(vec2(seed*91.7,seed*13.1));
    float h2=hash(vec2(seed*41.3+7.1,seed*67.9));
    vec3 g=mix(vec3(.032,.052,.07),vec3(.10,.145,.185),q.y*.8+.15*n1);
    g*=.82+tint*.55;
    float slats=step(h2,.42)*smoothstep(.48,.54,q.y+(h1-.5)*.35);
    float blind=.58+.34*fract(q.y*22.)-.10*step(.5,h1);
    g=mix(g,mix(vec3(.55,.56,.54),tint,.25)*.62,slats*blind);
    float cur=step(.68,h2)*smoothstep(.30,.0,min(q.x,1.-q.x));
    vec3 inr=mix(vec3(.022,.031,.040),vec3(.135,.15,.155),.35+.45*n1);
    inr=mix(inr,mix(vec3(.52,.5,.45),tint,.2)*.42,slats*blind*.8);
    inr=mix(inr,vec3(.30,.31,.32)*(.7+.3*sin(q.y*38.)),cur);
    float lit=step(.72,h1);
    float tv=step(.88,hash(vec2(seed*3.3,h1*9.1)));
    inr+=night*max(lit,shop)*vec3(1.08,.78,.50)*(.58+.5*n2);
    if(shop>.5)inr+=night*vec3(1.15,.88,.60)*(.35+.3*n1);
    inr+=night*tv*vec3(.18,.25,.36)*(.6+.4*sin(time*7.+seed*40.))*(1.-q.y*.5);
    // Furniture / counter silhouettes along the bottom of the glass.
    inr*=1.-smoothstep(.30,.05,q.y)*mix(.28,.52,h2);
    return g;
}
void main(){
    vec3 v=eye-point;
    float d=max(.001,length(v)); v/=d;
    vec3 norm=normalize(n);
    if(dot(norm,v)<0.)norm=-norm;
    int m=int(mat+.5);
    if(m==25||m==27){
        // Blended tire-smoke puff: the normal channel carries billboard corner
        // coordinates (x, y) and opacity (z); uv.x is the per-puff seed.
        vec2 q=n.xy;
        float seed=uv.x;
        float r=length(q);
        float puff=noise(q*1.7+seed*13.7)+.5*noise(q*3.9+seed*5.3)+.25*noise(q*7.3+seed*2.1);
        float mask=smoothstep(1.42,.30,r+(puff-.88)*.62);
        float alpha=clamp(n.z,0.,1.)*mask;
        if(alpha<.006)discard;
        vec3 amb=mix(vec3(.27,.29,.33),vec3(.56,.65,.76),.7);
        vec3 sc=tint*(amb+vec3(1.15,1.03,.83)*.30);
        sc=mix(sc,vec3(.129,.177,.292)+tint*.045,night);
        if(m==27)sc=mix(sc,environment(normalize(eye-point),2.),.35);
        vec3 fogC=mix(vec3(.65,.73,.797),vec3(.07,.113,.186),night);
        float ff=1.-exp(-max(d-12.,0.)*(.00151+night*.0011));
        sc=mix(sc,fogC,ff*.85);
        outputColor=vec4(grade(sc,(gl_FragCoord.xy-vec2(viewportX,0.))/resolution.xy*2.-1.),alpha);
        return;
    }
    if(m==16){
        // Vehicle touchscreen. Left ~55% holds three live exterior camera or
        // surround-view feeds; the right side is the heading-up route map,
        // which the cockpit draws as crisp geometry on top of this surface.
        // Top status strip and bottom dock are shared across the display.
        vec2 q=uv;
        vec3 side=normalize(vec3(-heading.z,0.,heading.x));
        float camW=.548;
        float cam=1.-step(camW,q.x);
        float pane=floor(min(q.x/camW*3.,2.999));
        float lateral=pane-1.;
        vec2 lens=vec2(fract(q.x/camW*3.)*2.-1.,(q.y-.49)*2.);
        vec3 axis=normalize(-heading+side*lateral*1.6);
        vec3 ray=normalize(axis+side*lens.x*.58+vec3(0.,lens.y*.38,0.));
        vec3 origin=car+vec3(0.,1.05,0.)-heading*(pane==1.?2.55:.05)+side*lateral*1.13;
        float range;
        vec3 feed=vec3(0.);
        if(tracing>.5)feed=traceRayB(origin,ray,1.35,false,32.,false,range);
        float bars=smoothstep(.895,.905,q.y)*(1.-smoothstep(.095,.105,q.y));
        float vignette=1.-.42*pow(abs(lens.y),2.4)-.18*abs(lens.x);
        vec3 cyan=vec3(.20,.77,.88);
        vec3 ui=vec3(.007,.013,.021);
        ui+=feed*cam*(1.-bars)*.78*vignette;
        // thin dividers between the camera panes
        float sep=1.-smoothstep(0.,.006,min(abs(q.x-camW/3.),abs(q.x-2.*camW/3.)));
        ui+=vec3(.010,.024,.036)*sep*cam*(1.-bars)*step(.5,tracing);
        if(tracing<.5&&cam>.5){
            // Raster-only telemetry mode, not a fake panorama camera. Numeric
            // speed/labels are drawn as geometry; shader channels carry live
            // normalized speed, RPM and engine load.
            vec2 t=vec2(q.x/camW,q.y);
            ui=vec3(.008,.019,.030);
            vec2 dial=(t-vec2(.50,.64))*vec2(1.,1.05);
            float radius=length(dial);
            float rim=1.-smoothstep(.004,.012,abs(radius-.255));
            float angle=fract(atan(dial.x,dial.y)/6.2831853+.5);
            float fill=step(angle,tint.r);
            ui+=rim*mix(vec3(.025,.07,.09),vec3(.10,.65,.75),fill);
            for(int i=0;i<2;i++){
                float row=.20+float(i)*.105;
                float value=i==0?tint.g:tint.b;
                float track=step(.36,t.x)*(1.-step(.91,t.x))
                    *step(row-.018,t.y)*(1.-step(row+.018,t.y));
                float live=step(t.x,.36+.55*value);
                ui+=track*mix(vec3(.025,.065,.085),i==0?vec3(.17,.65,.83):vec3(.22,.82,.57),live);
            }
            float edgeGlow=exp(-abs(t.x-.98)*35.)*.02;
            ui+=vec3(.0,edgeGlow,edgeGlow*1.4);
        }
        // status strip and screen scanline tint
        ui=mix(ui,vec3(.017,.031,.045),bars*.92);
        float edge=1.-smoothstep(0.,.004,abs(q.x-camW));
        ui+=vec3(.03,.13,.17)*edge*(1.-bars);
        // wrap-around cyan speed meter inside the camera column dock
        float speedBar=cam*(1.-step(.108,q.y))*step(abs(fract(q.x*46.)-.5),.34)
            *step(floor(q.x*46.)+.5,tint.r*25.2);
        ui+=cyan*speedBar*.72;
        // slight glow on the map side border
        float border=step(camW,q.x)*(1.-smoothstep(.0,.02,min(q.x-camW,1.-q.x)));
        ui+=vec3(.02,.07,.09)*border;
        outputColor=vec4(grade(ui,(gl_FragCoord.xy-vec2(viewportX,0.))/resolution.xy*2.-1.),1.);
        return;
    }
    vec2 p=point.xz;
    vec3 base=tint;
    float film=0.;
    if(m==28){
        float row=point.y*5.4;
        float seam=min(fract(row),1.-fract(row));
        float joint=1.-smoothstep(.015,.015+max(fwidth(row),.02),seam);
        base=tint*(.94+.07*noise(point.xz*2.7)-.08*joint);
    }
    float puddle=0.;
    if(m==24){
        // Burnout rubber: matte, speckled and darker along worn streaks.
        base=tint*(.62+.55*noise(p*43.)+.22*noise(p*11.3+2.7));
    }
    if(m==9){
        vec4 tree=texture(trees,uv);
        if(tree.a<.397)discard;
        base=tree.rgb/max(.57,tree.a);
        base=mix(base,vec3(dot(base,vec3(.3,.56,.14))),.225)*vec3(.83,.795,.78);
    }
    if(m==1||m==13){
        vec2 t=p*.064;
        vec3 land=texture(meadow,t).rgb;
        vec3 rock=texture(rocks,t).rgb*2.-1.;
        norm=normalize(norm+vec3(rock.x,0.,rock.y)*.48);
        float variation=noise(p*.039);
        base=land*mix(vec3(.68,.91,.87),vec3(.97,.97,.88),variation);
        base*=.83+.58*texture(meadow,t*3.39).g;
        if(m==13)base=vec3(.64,.59,.52)*(.4+texture(paving,p*.23).r);
        else base=mix(base,vec3(.36,.335,.28),1.-smoothstep(-5.,-2.,point.y));
    }
    if(m==2||m==7){
        vec2 st=p*.107;
        vec3 a=texture(paving,st).rgb;
        vec3 micro=texture(grain,st).rgb*2.-1.;
        vec3 fine=texture(grain,p*.64).rgb*2.-1.;
        float tracks=1.-smoothstep(.08,.56,abs(abs(abs(uv.x)-2.48)-.83));
        float patch=noise(p*.31)*.65+noise(p*.92)*.23+noise(p*4.6)*.12;
        // World-anchored low-frequency pooling, with porous dry islands and
        // slightly drier wheel tracks. Never put a mirror over the whole road.
        float basin=.62*noise(p*.115)+.26*noise(p*.39+7.2)+.12*noise(p*1.9);
        puddle=wet*smoothstep(.53,.65,basin-.035*tracks);
        film=wet*(.14+.30*smoothstep(.32,.76,patch))+.56*puddle;
        norm=normalize(norm+(vec3(micro.x,0.,micro.y)*.29+vec3(fine.x,0.,fine.y)*.083)*(1.-film*.87));
        vec2 ripple=vec2(sin(p.x*19.+time*7.),cos(p.y*17.-time*8.));
        norm=normalize(norm+vec3(ripple.x,0.,ripple.y)*puddle*rain*.009);
        base=a*vec3(.826,.91,1.02)*(.84+.23*patch-.087*tracks);
        if(m==7)base=mix(base,tint*.92,smoothstep(.14,.43,a.x+fine.x*.12));
        base*=1.-.25*film;
    }
    bool pane=false;
    vec3 interior=vec3(0.);
    if(m==14){
        vec2 joint=fract(vec2(uv.x*.68,uv.y*.72));
        float seam=smoothstep(.002,.024,min(joint.x,joint.y));
        base=tint*(.55+.24*seam+.23*texture(paving,p*.19).r);
    }
    // Detailed city facades. UV is metres along the wall (u) and metres above
    // the building base (v). Kind 12 = masonry, 18 = glazed curtain wall,
    // 19 = concrete ribbon-window office. Ground floors are shopfronts or
    // glazed lobbies; upper floors follow real bay and floor modules.
    if(city>.5&&(m==12||m==18||m==19)){
        float u=uv.x,v=uv.y;
        float groundH=m==18?4.6:(m==19?4.4:4.2);
        float floorH=m==18?3.8:(m==19?3.6:3.2);
        float bid=hash(vec2(tint.r*211.7+tint.g*97.3,tint.b*157.9));
        vec3 frame=vec3(.10,.115,.13);
        if(v<groundH){
            if(m==12){
                float bay=3.8;
                float bu=u/bay,bx=fract(bu),id=floor(bu);
                float edge=min(bx,1.-bx)*bay;
                if(v<.42){
                    base=tint*vec3(.46,.47,.48)*(.75+.35*texture(paving,vec2(u,v)*.8).r);
                    if(edge<.07)base*=.6;
                }else if(v<3.12){
                    float mull=min(edge,min(v-.42,3.12-v));
                    if(mull<.055){pane=false;base=frame;}
                    else{
                        base=windowPane(vec2(u-id*bay-.07,v-.48),vec2(bay-.14,3.12-.48-.06),id*1.37+bid+floor(tint.r*9.)*3.1,1.,tint,interior);
                        pane=true;
                        // Recessed door reveal with a brass pull handle.
                        if(hash(vec2(id*.5+bid,3.7))>.62){
                            float door=abs(bx-.25)*bay;
                            if(door<.045){pane=false;base=frame;}
                            if(door>.045&&door<.085&&v>1.05&&v<1.42){pane=false;base=vec3(.72,.65,.47);}
                        }
                    }
                }else{
                    // Fascia / sign band with painted shop-name lettering.
                    float pick=hash(vec2(id*.31+bid*17.,bid));
                    vec3 sc=pick<.30?vec3(.15,.21,.28):(pick<.52?vec3(.34,.14,.12):(pick<.70?vec3(.14,.27,.21):(pick<.86?vec3(.72,.67,.56):vec3(.12,.13,.15))));
                    base=sc*(.80+.26*texture(paving,vec2(u,v)*.7).r);
                    float ly=v-3.31;
                    if(ly>.04&&ly<.44&&fract(u*5.2)>.22&&fract(u*5.2)<.86
                        &&hash(vec2(floor(u*5.2)+bid*33.+id*7.,bid*5.))>.44)
                        base=mix(base,vec3(.93,.90,.82),.80);
                }
            }else{
                // Glazed lobby: tall panes, slim mullions and a solid fascia.
                float bay=m==18?2.6:3.2;
                float bu=u/bay,bx=fract(bu),id=floor(bu);
                float edge=min(bx,1.-bx)*bay;
                float head=m==18?groundH-.55:groundH-.75;
                float kick=.28;
                if(v>head){
                    base=tint*vec3(.74,.73,.70)*(.82+.24*texture(paving,vec2(u,v)*.5).r);
                    if(v>head+.12&&v<head+.42)base=mix(base,vec3(.13,.15,.17),.65);
                }else if(v<kick){
                    base=tint*vec3(.48,.49,.50);
                }else if(edge<.055){
                    pane=false;base=frame;
                }else{
                    base=windowPane(vec2(u-id*bay-.06,v-.34),vec2(bay-.12,head-.34-.05),id*2.11+bid+floor(tint.r*13.)*1.73,1.,tint,interior);
                    pane=true;
                    if(abs(fract(bu*2.)-.5)*bay<.035){pane=false;base=frame;}
                }
            }
        }else{
            float fy=(v-groundH)/floorH,fl=floor(fy),f=fract(fy),wy=f*floorH;
            if(m==12){
                float bay=2.9;
                float bx=fract(u/bay),id=floor(u/bay);
                float cx=(bx-.5)*bay;
                // Brick courses, mottling and rain streaks on the masonry.
                vec2 br=vec2(u*2.1+floor(v*7.4)*.5,v*7.4);
                vec2 bf=fract(br);
                float mortar=1.-smoothstep(.015,.06,min(bf.x,bf.y));
                float stain=noise(vec2(u*2.6,fl*.37+bid*5.))*smoothstep(.45,.95,1.-f);
                base*=.90+.18*noise(vec2(u*.9,v*1.1)+bid*3.)+.10*texture(paving,vec2(u,v*.6)*.37).r;
                base*=1.-.10*mortar-.075*stain;
                float seed=id*1.91+fl*17.31+bid*3.7;
                if(wy>.78&&wy<2.86&&abs(cx)<.91){
                    if(abs(cx)<.72&&wy>.93&&wy<2.71){
                        base=windowPane(vec2(cx+.72,wy-.93),vec2(1.44,1.78),seed,0.,tint,interior);
                        pane=true;
                        // Sash bars: one vertical, one horizontal.
                        if(abs(cx)<.036||abs(wy-2.02)<.026){pane=false;base=frame;}
                    }else{
                        base=mix(vec3(.62,.60,.56),tint,.28)*(.86+.18*texture(paving,vec2(u,v)*.9).r);
                    }
                }
                // Projecting sill, shadow line beneath it and floor band course.
                if(wy>.75&&wy<=.93&&abs(cx)<.96){
                    base=mix(vec3(.70,.68,.63),tint,.20)*(.9+.15*texture(paving,vec2(u,v)*.9).r);
                }
                if(wy>.93&&wy<1.05&&abs(cx)<.99)base*=.60;
                if(f<.045)base=mix(base,vec3(.58,.56,.52),.45);
                if(f>.045&&f<.078)base*=.82;
            }else if(m==19){
                float bay=3.2;
                float bx=fract(u/bay),id=floor(u/bay),edge=min(bx,1.-bx)*bay;
                base*=.86+.22*texture(paving,vec2(u,v)*.44).r;
                if(edge<.40){
                    base=tint*(.82+.22*noise(vec2(u*1.3,fl*.7+bid*9.)));
                    if(edge<.045||edge>.355)base*=.72;
                    pane=false;
                }else if(wy<.30||wy>floorH-.62){
                    base=tint*vec3(.80,.79,.76)*(.86+.2*texture(paving,vec2(u,v)*.6).r);
                    if((wy>.24&&wy<.30)||(wy>floorH-.66&&wy<floorH-.60))base*=.72;
                    pane=false;
                }else{
                    float y0=.30,y1=floorH-.62;
                    base=windowPane(vec2(u-id*bay-.40,wy-y0),vec2(bay-.80,y1-y0),id*1.37+fl*9.1+bid*4.3,0.,tint,interior);
                    pane=true;
                    if(abs(bx-.5)*bay<.032){pane=false;base=frame;}
                }
            }else{
                float bay=1.55;
                float bx=fract(u/bay),id=floor(u/bay),edge=min(bx,1.-bx)*bay;
                base*=.9+.16*texture(paving,vec2(u,v)*.5).r;
                if(wy<.34){
                    base=mix(vec3(.20,.23,.26),tint,.45)*(.78+.28*texture(paving,vec2(u,v)*.55).r);
                    pane=false;
                }else if(wy>floorH-.10){
                    base=mix(vec3(.16,.18,.21),tint,.4);
                    pane=false;
                }else if(edge<.042){
                    pane=false;base=frame;
                }else{
                    float y0=.34,y1=floorH-.10;
                    base=windowPane(vec2(u-id*bay,wy-y0),vec2(bay,y1-y0),id*1.73+fl*11.7+bid*5.9,0.,tint,interior);
                    pane=true;
                    if(abs(wy-(y0+2.25))<.03){pane=false;base=frame;}
                }
            }
        }
    }
    if(m==20){
        // Flat roof membrane / gravel, with seams, ponding stains and speckle.
        float n=noise(p*.21)+.5*noise(p*.63+3.7);
        base=tint*(.72+.33*n+.16*texture(paving,p*.13).r);
        vec2 seam=fract(p*.41);
        float joints=min(min(seam.x,1.-seam.x),min(seam.y,1.-seam.y));
        base*=.84+.16*smoothstep(.0,.035,joints);
        base*=.9+.14*hash(floor(p*9.75));
    }
    if(m==22){
        // Striped canvas awning with weave and a soft gradient to the lip.
        float stripe=step(.5,fract(uv.x*.78));
        base=tint*(.60+.40*stripe);
        base*=.78+.30*texture(paving,uv*vec2(2.4,1.6)+p*.07).r;
        base*=.86+.14*hash(floor(vec2(uv.x*19.,uv.y*9.)));
    }
    if(m==23){
        // Cut stone trim: plinths, cornices, parapets and balcony slabs.
        base=tint*(.82+.28*texture(paving,p*.21+point.y*vec2(.13,.07)).r)
            *( .90+.16*noise(vec2(p.x+p.y,point.y)*2.1));
    }
    if(m==11){
        float u=dot(p,vec2(1.,.85));
        float grainY=noise(vec2(u*.77,point.y*87.));
        float siding=smoothstep(.015,.11,fract(point.y*5.));
        base*=.68+.28*grainY+.13*siding;
    }
    if(m==15){
        // Leather/vinyl trim: fine grain bump (planar by dominant axis) over tint.
        vec2 lp=abs(norm.y)>.55?p*3.1:(abs(norm.x)>.55?vec2(point.z,point.y)*3.1:vec2(point.x,point.y)*3.1);
        vec3 gr=texture(grain,lp).rgb*2.-1.;
        norm=normalize(norm+vec3(gr.x,gr.y,0.)*.16);
        base=tint*(.78+.5*texture(grain,lp*2.7).g)*(.9+.2*noise(p*7.));
    }
    if(m==17){
        // Terrain with OSM land-use tint: natural grass/rock texture modulated
        // by the per-cell category colour, with fine grain and broad variation.
        vec2 t=p*.064;
        vec3 land=texture(meadow,t).rgb;
        vec3 rock=texture(rocks,t).rgb*2.-1.;
        norm=normalize(norm+vec3(rock.x,0.,rock.y)*.38);
        float n=noise(p*.33);
        float broad=noise(p*.061+3.1);
        float lum=dot(tint,vec3(.30,.59,.11));
        vec3 natural=mix(tint*1.18,tint*.80,land.g);
        natural=mix(natural,land*vec3(.92,.96,.88),.22+.16*(1.-smoothstep(.18,.65,lum)));
        base=natural*(.80+.31*n+.13*broad+land.r*.16)*(.94+.10*texture(paving,p*.045).r);
    }
    float nd=max(0.,dot(norm,sun));
    float visibility=shade(nd)*(1.-overcast*.62);
    if(tracing>.5&&nd>.001&&length(point-car)<9.&&m!=3&&m!=9){
        // Ray-traced soft shadow of the cars themselves (exact silhouette,
        // sun-disc penumbra), multiplied over the shadow map's world casters.
        visibility*=mix(1.,traceShadow(point,norm),.92);
    }
    vec3 refl=reflect(-v,norm);
    float spec=max(dot(refl,sun),0.);
    float fr=pow(1.-clamp(dot(norm,v),0.,1.),4.);
    float golden=(1.-smoothstep(.08,.46,sun.y))*(1.-smoothstep(.60,.98,night));
    vec3 sunlight=mix(vec3(1.15,1.03,.83),vec3(1.65,.76,.32),golden);
    vec3 direct=sunlight*nd*visibility;
    vec3 ambient=mix(vec3(.26,.28,.325),vec3(.545,.64,.75),norm.y*.5+.5);
    vec3 c=base*(ambient+direct*.788);
    c=mix(c,base*(vec3(.129,.177,.292)+direct*.105),night);
    if(pane){
        vec3 glass=d<39.?traceRay(point+norm*.02,refl,1.8,false):environment(refl,2.46);
        // Fresnel: room/lights dominate face-on, sky/building reflections at grazing angles.
        float nv=clamp(dot(norm,v),0.,1.);
        float f5=.045+.955*pow(1.-nv,5.);
        c=interior*(1.-.52*f5)+glass*(.12+.76*f5);
        c+=vec3(1.,.92,.8)*visibility*(pow(spec,240.)*1.1+pow(spec,28.)*.07)*(1.-night);
    }
    if(m==9)c=base*(vec3(.59,.685,.78)+visibility*vec3(.63,.57,.43))*(1.-.78*night);
    if(m==3){
        vec2 ripple=texture(rocks,p*vec2(.033,.103)+time*.013).xy-.5;
        ripple+=texture(rocks,p*vec2(.086,.271)-time*.032).xy-.5;
        vec3 water=normalize(norm+vec3(ripple.x,0.,ripple.y)*.26);
        vec3 reflected=reflect(-v,water);
        vec3 waterRefl=environment(reflected,1.6);
        if(tracing>.5&&d<48.)waterRefl=traceRay(point+norm*.015,reflected,1.1,true);
        c=mix(vec3(.035,.24,.265)*(1.-night*.83),waterRefl,.42+.45*fr);
        c+=vec3(1.,.91,.67)*pow(max(0.,dot(reflected,sun)),123.)*(1.-night);
    }
    if(m==2||m==7){
        float gloss=.035+.12*fr+film*(.16+.20*fr)+puddle*(.30+.16*fr);
        vec3 reflected=environment(refl,3.);
        if(puddle>.10&&d<46.){
            vec3 ray=traceRay(point+norm*.015,refl,mix(2.3,.65,puddle),true);
            reflected=mix(reflected,ray,smoothstep(.10,.65,puddle)*(1.-smoothstep(32.,46.,d)));
        }
        // Emissive signs/lights remain visible in pools even in sun shadow.
        // The traced neon reflection is multiplied by pooling, not painted on.
        c=mix(c,reflected,clamp(gloss,0.,.9));
        c+=vec3(1.,.83,.69)*pow(spec,55.)*visibility*(.09+.56*film)*(1.-night);
    }
    if(m==1||m==2||m==7||m==0||m==13){
        vec3 delta=point-car;
        vec2 local=vec2(dot(delta,vec3(-heading.z,0.,heading.x)),dot(delta,heading));
        float footprint=length(max(abs(local)-vec2(.835,1.91),vec2(0.)));
        if(abs(delta.y)<.44)c*=.175+.825*smoothstep(.0,.76,footprint);
    }
    if(m==4)c=tint*(1.09+night*.48);
    if(m==26)c=tint*(1.2+night*2.2);
    if(m==5||m==6||m==10){
        float lod=m==10?2.25:(m==6?1.25:.88);
        vec3 env=d<36.?traceRay(point+norm*.012,refl,lod,false):environment(refl,lod);
        float fresnel=.1+.88*fr;
        if(m==5)c=mix(tint*.15,env,.49+.49*fr);
        if(m==6){
            // Two-layer automotive finish: tinted metallic basecoat beneath a
            // neutral dielectric clearcoat. Fresnel suppresses diffuse energy
            // toward grazing angles, rather than bleaching the paint white.
            float nv=clamp(dot(norm,v),0.,1.);
            float coat=.04+.96*pow(1.-nv,5.);
            vec3 metallic=env*mix(vec3(.18),tint,.72);
            vec3 under=c*.90+metallic*(.17+.12*fr);
            c=under*(1.-coat)+env*coat;
            vec3 halfV=normalize(v+sun);
            float nh=max(0.,dot(norm,halfV));
            float alpha2=.0081;
            float denom=nh*nh*(alpha2-1.)+1.;
            float ggx=alpha2/(3.14159265*denom*denom);
            c+=vec3(1.,.91,.79)*min(ggx,18.)*.085*visibility*(1.-night);
            float flakes=smoothstep(.97,1.,hash(floor(point.xz*1100.)));
            c+=tint*flakes*.035*nd*visibility*(1.-night);
        }
        if(m==10)c=mix(c,env,.41+.38*fr);
        if(m!=6)c+=vec3(1.,.92,.83)*visibility*(pow(spec,290.)*1.7+pow(spec,34.)*.15)*(1.-night);
    }
    if(m==8)c=tint*(.978+.048*hash(floor(point.xy*1180.)));
    vec3 beam=point-car;
    float ax=dot(beam,heading);
    float offset=abs(dot(beam,vec3(-heading.z,0.,heading.x)));
    float lamp=(1.-smoothstep(.11,.35,abs(beam.y-.65)/max(1.,ax)))*(1.-smoothstep(.21,.49,max(0.,offset-.72)/max(1.,ax)));
    if(ax>1.95&&m!=4&&m!=8)c+=night*min(base,vec3(.68))*vec3(1.39,1.44,1.47)*lamp*(1.-smoothstep(11.,74.,ax));
    vec3 fog=mix(vec3(.65,.73,.797),vec3(.07,.113,.186),night);
    float f=1.-exp(-max(d-12.,0.)*(.00151+night*.0011));
    // Fully blend distant geometry before its batch is culled, preventing
    // visible buildings from abruptly appearing at a fixed cell boundary.
    f=max(f,smoothstep(740.,900.,d));
    c=mix(c,fog,m==3?f*.15:f);
    outputColor=vec4(grade(c,(gl_FragCoord.xy-vec2(viewportX,0.))/resolution.xy*2.-1.),1.);
}
