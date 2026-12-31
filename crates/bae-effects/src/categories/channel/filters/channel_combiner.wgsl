fn shade(p:vec2f)->vec4f{
    let base=fx_unpremult(fx_sample(input_tex, u.images[0], p, false));var c=base;
    if value(2)!=0. && u.images[1].size.x!=0u{c=fx_unpremult(sample_layer(map_a,u.images[1],p,false));}
    let input_mode=i32(value(5));let output_mode=i32(value(6));let hsl=fx_hsl(c.rgb);
    let y=fx_luma(c.rgb);var rgb=base.rgb;var a=base.a;
    if input_mode<=5 {
        // Full-image conversions take both colour and coverage from the
        // selected layer. A single-channel transfer edits the destination.
        a=c.a;
        switch input_mode {
            case 1:{rgb=hsl.xzy;}
            case 2:{rgb=fx_rgb(c.rbg);}
            // Studio-range YUV, with neutral chroma at half scale.
            case 3:{
                let uv=(c.br-y)*(.875/vec2f(1.772,1.402));
                rgb=vec3f((16.+220.*y)/256.,.5+uv);
            }
            case 4:{
                let l=(256.*c.r-16.)/220.;
                let uv=(c.gb-.5)/.875;
                rgb=l+vec3f(1.402*uv.y,-.344136*uv.x-.714136*uv.y,1.772*uv.x);
            }
            default:{rgb=c.rgb*c.a;}
        }
        if value(7)!=0.{rgb=1.-rgb;}
    }else{
        var val=0.;
        switch input_mode{
            case 7:{val=c.r;} case 8:{val=c.g;} case 9:{val=c.b;} case 10:{val=c.a;}case 12:{val=hsl.x;}
            case 13:{val=hsl.z;}case 14:{val=y;}case 15:{val=hsl.y;}
            case 16:{val=max(c.r,max(c.g,c.b))-min(c.r,min(c.g,c.b));}
            case 18:{val=min(c.r,min(c.g,c.b));}case 19:{val=max(c.r,max(c.g,c.b));}
            default:{}
        }
        if value(7)!=0.{val=1.-val;}
        let dest=select(output_mode,output_mode-9,output_mode>=10);
        if output_mode>=10 {rgb=vec3f(0);a=1.;}
        switch dest{
            case 1:{rgb.r=val;} case 2:{rgb.g=val;} case 3:{rgb.b=val;}
            case 4:{a=val;if output_mode>=10{rgb=vec3f(1);}}
            case 6,7,8:{
                var h=fx_hsl(rgb);
                if output_mode>=10 {h=vec3f(0.,1.,.5);}
                if dest==6 {h.x=val;} else if dest==7 {h.z=val;} else {h.y=val;} rgb=fx_rgb(h);
            }
            default:{}
        }
    }
    if value(8)!=0.{a=1.;}
    return vec4f(rgb*a,a);
}
