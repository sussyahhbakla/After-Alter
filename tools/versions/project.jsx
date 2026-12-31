(function(){var I=app.project.items,P=I.addComp('PRE',320,180,1,4,25),o=[];function tr(l){return l.property('ADBE Transform Group')}function T(n,f){try{f()}catch(e){o.push(n+': '+e)}}
T('pre',function(){var s=P.layers.addSolid([.2,.6,.9],'blue',320,180,1),k=tr(s).property('ADBE Opacity');k.setValueAtTime(0,30);k.setValueAtTime(2,100);P.layers.addText('inner')});
var M=I.addComp('MAIN',640,360,1,4,25);
T('bg',function(){var b=M.layers.addSolid([.15,.1,.2],'bg',640,360,1);var e=b.property('ADBE Effect Parade').addProperty('ADBE Fill');e.property(3).setValue([.1,.2,.3,1])});
T('solid',function(){var s=M.layers.addSolid([.9,.4,.2],'box',160,120,1),p=tr(s).property('ADBE Position');p.setValueAtTime(0,[120,120]);p.setValueAtTime(2,[420,220]);var e=s.property('ADBE Effect Parade').addProperty('ADBE Gaussian Blur 2');e.property(1).setValue(6);var d=s.property('ADBE Effect Parade').addProperty('ADBE Drop Shadow');d.property(4).setValue(12);
var m=s.property('ADBE Mask Parade').addProperty('ADBE Mask Atom'),h=new Shape();h.vertices=[[10,10],[150,10],[150,110],[10,110]];h.closed=true;m.property('ADBE Mask Shape').setValue(h);m.property('ADBE Mask Feather').setValue([8,8])});
T('shape',function(){var h=M.layers.addShape();h.name='shape';var g=h.property('ADBE Root Vectors Group').addProperty('ADBE Vector Group'),c=g.property('ADBE Vectors Group');c.addProperty('ADBE Vector Shape - Ellipse').property('ADBE Vector Ellipse Size').setValue([90,90]);c.addProperty('ADBE Vector Graphic - Fill').property('ADBE Vector Fill Color').setValue([.2,.9,.4,1]);tr(h).property('ADBE Position').setValue([500,90])});
T('text',function(){var t=M.layers.addText('BAE 兼容');tr(t).property('ADBE Position').setValue([60,320]);tr(t).property('ADBE Rotate Z').expression='time*10'});
T('null',function(){var n=M.layers.addNull();n.name='null';tr(n).property('ADBE Position').setValue([320,180]);M.layer('shape').parent=n});
T('pre in main',function(){var l=M.layers.add(P);l.name='nested';tr(l).property('ADBE Scale').setValue([50,50]);tr(l).property('ADBE Position').setValue([540,280]);l.blendingMode=BlendingMode.SCREEN});
T('folder',function(){I.addFolder('夹子')});
return 'layers '+M.numLayers+(o.length?' problems '+o.join(' ; '):'')})()
