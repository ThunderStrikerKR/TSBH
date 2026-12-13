#![cfg(test)]
//! Regression tests owned by the scrollbar component.











// Composite widgets import primitive renderers from their owning modules.











// Shared table primitives used by reception and other composite widgets.

#[cfg(test)]
mod fixed_scroll_panel_contract_tests {
    #[test]
    fn order_detail_panes_delegate_frame_title_and_scroller_to_shared_component(){
        let source=include_str!("../order_history_detail.rs");
        let section=source.split("fn section_panel(").nth(1).unwrap()
            .split("fn overview(").next().unwrap();
        assert!(section.contains("crate::card::fixed_scroll_panel("));
        assert!(!section.contains("egui::ScrollArea::vertical()"));
        assert!(!section.contains("ui.painter().rect("));
    }
}


#[cfg(test)]
mod shared_scrollbar_rendered_geometry_tests{
    use eframe::egui::{self,Rect,Vec2,Sense};
    use crate::{scrollbar};
    use crate::ui_test_support::{test_context,assert_geometry_value,assert_rect_geometry,assert_rect_inside};

    #[test]
    fn stable_form_rail_preserves_native_width_during_transitions(){
        use crate::ui_test_support::{begin_component_geometry,finish_component_geometry,assert_form_controls,assert_painted_caption};
        for scale in [1.0_f32,1.25,1.5,1.75,2.0]{
            let ctx=test_context();
            let screen=Rect::from_min_size(egui::Pos2::ZERO,Vec2::new(800.0,600.0));
            let mut baseline:Option<Rect>=None;
            for tall in [false,true,false]{
                for frame in 0..8{
                    let mut field=String::new();
                    // Supply monitor DPI, not an app zoom change that rescales the initial 10000pt viewport.
                    let mut raw=egui::RawInput{screen_rect:Some(screen),
                        time:Some(ctx.input(|i|i.time)+0.05),predicted_dt:0.05,..Default::default()};
                    raw.viewports.get_mut(&raw.viewport_id).expect("test viewport")
                        .native_pixels_per_point=Some(scale);
                    let output=ctx.run(raw,|ctx|{
                        assert_eq!(ctx.input(|i|i.content_rect()),screen,"stable form test screen");
                        assert_eq!(ctx.pixels_per_point(),scale,"stable form test DPI");
                        begin_component_geometry();
                        egui::CentralPanel::default().show(ctx,|ui|{
                            scrollbar::fixed_form_viewport(ui,"stable-form-transition",200.0,|body|{
                                let width=body.available_width();
                                crate::input::flexible_text_field(body,&mut field,width,"합성 입력");
                                let width=body.available_width();
                                crate::button::action_with_min_width(body,"주소 검색",crate::theme::ButtonRole::Standard,true,width);
                                if tall{body.allocate_exact_size(Vec2::new(1.0,650.0),Sense::hover());}
                            });
                        });
                    });
                    let samples=finish_component_geometry(screen);
                    assert_eq!(assert_form_controls(&samples,0.5),2,"native input and button must remain visible");
                    let field=samples.iter().find(|s|s.role=="input"&&s.form.is_some()).expect("native input sample");
                    let button=samples.iter().find(|s|s.role=="button"&&s.form.is_some()).expect("native action sample");
                    if let Some(old)=baseline{assert_rect_geometry("stable form input",field.rect,old,0.5);}
                    else{baseline=Some(field.rect);}
                    assert_geometry_value("form","action right",button.rect.right(),field.rect.right(),0.5);
                    // Independent approved footprint: 10pt rail + 4pt inner + 4pt outer + 12pt clearance.
                    let outer=field.form.expect("native form bounds").outer;
                    assert_geometry_value("form","stable total rail budget",outer.right()-field.rect.right(),30.0,0.5);
                    assert_painted_caption(&output,"주소 검색",button.rect);
                    let form=field.form.unwrap();
                    assert_rect_inside("stable form outer",form.outer,screen,0.5);
                    if frame==7{
                        let reserved=form.outer.right()-form.inner.right();
                        if tall{
                            assert_geometry_value("form","native rail reserved",reserved,18.0,1.0);
                            let mut rails=Vec::new();
                            fn collect(shape:&egui::Shape,clip:Rect,inner:Rect,rails:&mut Vec<(Rect,Rect)>){
                                match shape{
                                    egui::Shape::Rect(r) if r.rect.left()>=inner.right()-0.5
                                        &&r.rect.width()>0.0&&r.rect.width()<=20.0
                                        &&r.rect.height()>=40.0=>rails.push((r.rect,clip)),
                                    egui::Shape::Vec(shapes)=>for s in shapes{collect(s,clip,inner,rails);},
                                    _=>{}
                                }
                            }
                            for shape in &output.shapes{collect(&shape.shape,shape.clip_rect,form.inner,&mut rails);}
                            assert!(!rails.is_empty(),"overflowing form must paint a native rail");
                            for (rail,clip) in rails{
                                assert_rect_inside("form rail",rail,form.outer,1.0);
                                assert_rect_inside("form rail paint",rail,clip,1.0);
                                assert!(rail.left()>=field.rect.right()+16.0-0.5,
                                    "actual painted rail must preserve 16pt form clearance: {rail:?} {:?}",field.rect);
                            }
                        }else{
                            assert_geometry_value("form","hidden rail",reserved,0.0,1.0);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn native_vertical_rail_reserves_role_width_and_preserves_viewport_on_scroll(){
        for role in [scrollbar::ManagementScrollRole::Standard,scrollbar::ManagementScrollRole::Table]{
            let ctx=test_context();
            let mut baseline:Option<(Rect,Rect)>=None;
            for offset in [0.0,120.0,300.0,0.0]{
                let mut actual=None;
                let mut final_output=None;
                // Native scroll animations settle without changing production style.
                for _ in 0..8{
                    final_output=Some(ctx.run(egui::RawInput{
                        screen_rect:Some(Rect::from_min_size(egui::Pos2::ZERO,Vec2::new(800.0,600.0))),
                        time:Some(ctx.input(|i|i.time)+0.05),predicted_dt:0.05,
                        ..Default::default()
                    },|ctx|{
                        egui::CentralPanel::default().show(ctx,|ui|{
                            scrollbar::apply_management_scroll_role(ui,role);
                            let width=ui.available_width();
                            let style=ui.spacing().scroll;
                            let scroll=scrollbar::scroll_area(scrollbar::ScrollAxes::Vertical)
                                .id_salt("native-rail-geometry")
                                .scroll_bar_visibility(egui::containers::scroll_area::ScrollBarVisibility::AlwaysVisible)
                                .vertical_scroll_offset(offset).max_height(200.0).auto_shrink([false,false])
                                .show(ui,|body|{
                                    let rect=body.allocate_exact_size(Vec2::new(100.0,800.0),Sense::hover()).0;
                                    body.painter().rect_filled(rect,0.0,egui::Color32::from_rgb(73,147,211));
                                    rect
                                });
                            let next=ui.allocate_exact_size(Vec2::new(60.0,20.0),Sense::hover()).0;
                            actual=Some((scroll.inner_rect,scroll.inner,scroll.state.offset.y,next,width,style));
                        });
                    }));
                }
                let (viewport,content,actual_offset,next,width,style)=actual.expect("native scroll geometry");
                assert_geometry_value("scrollbar","width reserved",width-viewport.width(),style.allocated_width(),1.0);
                assert_geometry_value("scrollbar","viewport height",viewport.height(),200.0,1.0);
                assert_geometry_value("scrollbar","offset",actual_offset,offset,1.0);
                assert_geometry_value("scrollbar","content translation",viewport.top()-content.top(),actual_offset,1.0);
                if let Some((old,old_next))=baseline{
                    assert_rect_geometry("scroll viewport",viewport,old,0.5);
                    assert_rect_geometry("after scroll viewport",next,old_next,0.5);
                }else{baseline=Some((viewport,next));}
                // Inspect the actual native paint commands, not the requested style.
                let output=final_output.expect("native scroll paint");
                let mut rail_rects=Vec::new();
                fn collect(shape:&egui::Shape,viewport:Rect,out:&mut Vec<Rect>){
                    match shape{
                        egui::Shape::Rect(r) if r.rect.left()>=viewport.right()-1.0
                            && r.rect.width()>0.0&&r.rect.width()<=20.0
                            && r.rect.height()>=40.0=>out.push(r.rect),
                        egui::Shape::Vec(shapes)=>for s in shapes{collect(s,viewport,out);},
                        _=>{}
                    }
                }
                for shape in &output.shapes{collect(&shape.shape,viewport,&mut rail_rects);}
                let rail_bounds=Rect::from_min_max(
                    egui::pos2(viewport.right(),viewport.top()),
                    egui::pos2(viewport.right()+style.allocated_width(),viewport.bottom()));
                assert!(!rail_rects.is_empty(),"missing native scrollbar paint: {viewport:?}");
                for rect in rail_rects{assert_rect_inside("native scrollbar paint",rect,rail_bounds,2.0);}
            }
        }
    }
}
