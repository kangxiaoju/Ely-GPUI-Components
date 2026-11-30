use super::{layout::EmailLayout, model::*, HtmlEmailEditor};
use gpui::{point, px, TestAppContext};

#[gpui::test]
fn hard_breaks_preserve_blank_lines_and_caret_offsets(cx: &mut TestAppContext) {
    cx.update(crate::theme::Theme::init);
    let (_, cx) = cx.add_window_view(|window, cx| HtmlEmailEditor::new(EmailDocument::default(), window, cx));
    cx.update(|window, _| {
        for separator in ["\n", "\r\n", "\r", "\u{2028}", "\u{2029}"] {
            let source = format!("{separator}first{separator}{separator}中文{separator}");
            let document = EmailDocument::from_blocks(vec![EmailBlock {
                id: 1,
                kind: EmailBlockKind::Paragraph(EmailParagraph { content: EmailText::plain(&source), ..Default::default() }),
            }]).unwrap();
            let mut layout = EmailLayout::default();
            layout.arrange(&document, px(800.), window);
            let mut offset = 0;
            let mut previous_y = None;
            for (line, expected) in layout.lines.iter().zip(["", "first", "", "中文", ""]) {
                let shown: String = line.fragments.iter().map(|fragment| &source[fragment.start..fragment.end]).collect();
                assert_eq!(shown, expected, "separator {separator:?}");
                let point = EmailPoint { block: 1, cell: 0, offset };
                let caret = layout.caret(point).expect("caret on every hard line, including empty lines");
                assert!(previous_y.is_none_or(|y| caret.origin.y > y), "separator {separator:?}");
                assert_eq!(layout.hit(caret.origin + gpui::point(px(0.), caret.size.height / 2.)).unwrap(), point);
                previous_y = Some(caret.origin.y);
                offset += expected.len() + separator.len();
            }
            assert_eq!(layout.lines.len(), 5, "separator {separator:?}");
            assert_eq!(document.blocks[0].kind, EmailBlockKind::Paragraph(EmailParagraph { content: EmailText::plain(&source), ..Default::default() }));
            let shapes = layout.shape_count;
            layout.arrange(&document, px(800.), window);
            assert_eq!(layout.shape_count, shapes, "unchanged multiline layout remains cached");
        }
    });
}

#[gpui::test]
fn imported_pre_and_table_cell_breaks_keep_separate_visual_lines(cx: &mut TestAppContext) {
    cx.update(crate::theme::Theme::init);
    let (_, cx) = cx.add_window_view(|window, cx| HtmlEmailEditor::new(EmailDocument::default(), window, cx));
    cx.update(|window, _| {
        let document = EmailDocument::from_html("<pre>first\n\n中文\n</pre><table><tr><td>left\nright<br>last</td></tr></table>").unwrap();
        let original = document.clone();
        let mut layout = EmailLayout::default();
        layout.arrange(&document, px(800.), window);
        let pre = document.blocks.iter().find(|block| matches!(&block.kind, EmailBlockKind::Paragraph(paragraph) if paragraph.kind == EmailParagraphKind::Code)).unwrap();
        let table = document.blocks.iter().find(|block| matches!(block.kind, EmailBlockKind::Table(_))).unwrap();
        assert_eq!(layout.lines.iter().filter(|line| line.block == pre.id).count(), 4);
        assert_eq!(layout.lines.iter().filter(|line| line.block == table.id && line.cell == 0).count(), 3);
        for block in [pre, table] {
            let lines: Vec<_> = layout.lines.iter().filter(|line| line.block == block.id).collect();
            assert!(lines.windows(2).all(|pair| (pair[1].origin.y - pair[0].origin.y - pair[0].height).abs() < px(0.001)), "line geometry: {:?}", lines.iter().map(|line| (line.origin.y, line.height)).collect::<Vec<_>>());
        }
        assert_eq!(document, original, "layout never rewrites authored mail content");
    });
}

#[gpui::test]
fn soft_wrapping_after_hard_break_keeps_absolute_byte_offsets(cx: &mut TestAppContext) {
    cx.update(crate::theme::Theme::init);
    let (_, cx) = cx.add_window_view(|window, cx| HtmlEmailEditor::new(EmailDocument::default(), window, cx));
    cx.update(|window, _| {
        let tail = "中文 word 👩‍👩‍👧‍👦 ".repeat(16);
        let source = format!("head\n{tail}");
        let document = EmailDocument::from_blocks(vec![EmailBlock {
            id: 1,
            kind: EmailBlockKind::Paragraph(EmailParagraph { content: EmailText::plain(&source), ..Default::default() }),
        }]).unwrap();
        let mut layout = EmailLayout::default();
        layout.arrange(&document, px(180.), window);
        assert!(layout.lines.len() > 3, "second hard line must also wrap");
        let shown: String = layout.lines[1..].iter().flat_map(|line| line.fragments.iter()).map(|fragment| &source[fragment.start..fragment.end]).collect();
        assert_eq!(shown, tail, "soft wrapping retains all bytes after the hard break");
        for (index, line) in layout.lines.iter().enumerate().skip(1) {
            let start = line.fragments.iter().map(|fragment| fragment.start).min().unwrap();
            assert!(start >= "head\n".len());
            let (point, affinity) = layout.hit_with_affinity(line.origin + point(px(0.), line.height / 2.)).unwrap();
            assert_eq!(point, EmailPoint { block: 1, cell: 0, offset: start });
            assert_eq!(affinity, Some(index));
            assert_eq!(layout.caret_with_affinity(point, affinity).unwrap().origin.y, line.origin.y);
        }
    });
}

#[gpui::test]
fn hard_break_retains_bidi_embedding_from_before_the_break(cx: &mut TestAppContext) {
    cx.update(crate::theme::Theme::init);
    let (_, cx) = cx.add_window_view(|window, cx| HtmlEmailEditor::new(EmailDocument::default(), window, cx));
    cx.update(|window, _| {
        let source = "left \u{202b}אב\u{2028}---\u{202c} tail";
        let document = EmailDocument::from_blocks(vec![EmailBlock {
            id: 1,
            kind: EmailBlockKind::Paragraph(EmailParagraph { content: EmailText::plain(source), ..Default::default() }),
        }]).unwrap();
        let mut layout = EmailLayout::default();
        layout.arrange(&document, px(800.), window);
        assert_eq!(layout.lines.len(), 2);
        let start = source.find('\u{2028}').unwrap() + '\u{2028}'.len_utf8();
        let bidi = unicode_bidi::BidiInfo::new(source, None);
        let (levels, runs) = bidi.visual_runs(&bidi.paragraphs[0], start..source.len());
        let expected: Vec<_> = runs.into_iter().map(|range| { let rtl = levels[range.start].is_rtl(); (range, rtl) }).collect();
        let actual: Vec<_> = layout.lines[1].fragments.iter().map(|fragment| (fragment.start..fragment.end, fragment.rtl)).collect();
        assert_eq!(actual, expected, "line-local reordering keeps the resolved paragraph context");
        assert!(layout.lines[1].fragments.iter().any(|fragment| fragment.rtl && fragment.start <= start && fragment.end >= start + 3), "neutral text retains its preceding RTL embedding");
    });
}

#[gpui::test]
fn mixed_size_baseline_and_arabic_latin_hit_test(cx: &mut TestAppContext) {
    cx.update(crate::theme::Theme::init);
    let (_, cx) = cx.add_window_view(|window, cx| HtmlEmailEditor::new(EmailDocument::default(), window, cx));
    cx.update(|window, _| {
        let mut document = EmailDocument::from_plain("Latin العربية end").unwrap();
        let block = document.first_point().block;
        document.format(&EmailSelection { anchor: EmailPoint { block, cell: 0, offset: 6 }, head: EmailPoint { block, cell: 0, offset: 20 } }, &EmailFormat::Size(Some(28))).unwrap();
        let mut layout = EmailLayout::default();
        layout.arrange(&document, px(600.), window);
        let line = &layout.lines[0];
        assert!(line.height > px(30.));
        assert!(line.fragments.iter().any(|fragment| fragment.rtl));
        assert!(line.fragments.iter().any(|fragment| !fragment.rtl));
        // GPUI TestPlatform shapes all glyphs LTR, including embedding controls.
        // Exercise the production cluster mapper with visual RTL glyph positions;
        // real-platform shaping is covered by the interactive prototype probe.
        let glyphs=(0..7).map(|index|(index*2,px((6-index)as f32*20.))).collect();
        let clusters=super::layout::map_clusters("Latin العربية end",6..20,px(60.),px(140.),true,glyphs);
        let mut stops=std::collections::BTreeMap::new();
        for cluster in &clusters{stops.insert(cluster.range.start,cluster.x+cluster.width);stops.insert(cluster.range.end,cluster.x);}
        let arabic:Vec<_>=stops.iter().map(|(offset,x)|(*offset,*x)).collect();
        assert!(arabic.windows(2).all(|pair|pair[0].1>=pair[1].1));
        let mut fixture=line.clone();fixture.clusters=std::sync::Arc::new(clusters);fixture.stops=std::sync::Arc::new(arabic.clone());
        let mut fixture_layout=EmailLayout::default();fixture_layout.lines.push(fixture.clone());
        for(offset,x)in arabic{let hit=fixture_layout.hit(point(fixture.origin.x+x,fixture.origin.y+fixture.height/2.)).unwrap();assert_eq!(hit.offset,offset);}
        assert!(line.fragments.iter().map(|fragment| fragment.shape.ascent).any(|ascent| ascent < line.ascent));
    });
}

#[gpui::test]
fn unchanged_revision_reuses_layout_and_long_text_wraps_on_graphemes(cx: &mut TestAppContext) {
    cx.update(crate::theme::Theme::init);
    let (_, cx) = cx.add_window_view(|window, cx| HtmlEmailEditor::new(EmailDocument::default(), window, cx));
    cx.update(|window, _| {
        let document = EmailDocument::from_plain(&"中文 👩‍👩‍👧‍👦 Arabic العربية ".repeat(1000)).unwrap();
        let mut layout = EmailLayout::default();
        let bytes_before=super::layout::shaped_bytes();
        layout.arrange(&document, px(300.), window);
        assert!(layout.lines.len() > 100);
        let shapes = layout.shape_count;
        assert!(super::layout::shaped_bytes()-bytes_before < document.to_plain().len()*12, "total shaped bytes must remain linear, including contextual line reshaping");
        layout.arrange(&document, px(300.), window);
        assert_eq!(layout.shape_count, shapes);
        for line in &layout.lines { assert!(line.width <= px(340.)); }
    });
}

#[gpui::test]
fn ligature_paint_origin_is_not_an_internal_caret_position(cx: &mut TestAppContext) {
    cx.update(crate::theme::Theme::init);
    let (_, cx) = cx.add_window_view(|window, cx| HtmlEmailEditor::new(EmailDocument::default(), window, cx));
    cx.update(|window, _| {
        let document = EmailDocument::from_plain("لا").unwrap();
        let mut layout = EmailLayout::default(); layout.arrange(&document, px(400.), window);
        let line = &layout.lines[0];
        for fragment in line.fragments.iter() {
            for glyph in fragment.shape.runs.iter().flat_map(|run| &run.glyphs).filter(|glyph| glyph.index >= fragment.prefix && glyph.index < fragment.prefix + fragment.end - fragment.start) {
                assert_eq!(fragment.glyph_shift(glyph.index), px(0.), "unjustified ligatures keep their shaped origin");
            }
        }
        assert_eq!(line.fragments[0].shape.font_size, window.text_style().font_size.to_pixels(window.rem_size()));
    });
}

#[gpui::test]
fn wrap_head_affinity_and_style_run_visits_are_explicit(cx: &mut TestAppContext) {
    cx.update(crate::theme::Theme::init);
    let (_, cx) = cx.add_window_view(|window, cx| HtmlEmailEditor::new(EmailDocument::default(), window, cx));
    cx.update(|window, _| {
        let mut content = EmailText::plain(&"word ".repeat(800));
        for index in (0..content.text.len()).step_by(5) { content.format(index..index + 4, &EmailFormat::Bold(index % 10 == 0)).unwrap(); }
        let runs = content.runs.len();
        let document = EmailDocument::from_blocks(vec![EmailBlock { id: 1, kind: EmailBlockKind::Paragraph(EmailParagraph { content, ..EmailParagraph::default() }) }]).unwrap();
        let mut layout = EmailLayout::default(); let visits_before = super::layout::run_visits(); layout.arrange(&document, px(160.), window);
        assert!(super::layout::run_visits() - visits_before < runs * 12, "run traversal must be local to each line and fragment");
        let second = &layout.lines[1];
        let (point, affinity) = layout.hit_with_affinity(second.origin + point(px(0.), second.height / 2.)).unwrap();
        let caret = layout.caret_with_affinity(point, affinity).unwrap();
        assert_eq!(caret.origin.y, second.origin.y);
    });
}

#[gpui::test]
fn inline_image_shares_text_baseline_and_atomic_hit_geometry(cx: &mut TestAppContext) {
    cx.update(crate::theme::Theme::init);
    let (_,cx)=cx.add_window_view(|window,cx|HtmlEmailEditor::new(EmailDocument::default(),window,cx));
    cx.update(|window,_| {
        let mut document=EmailDocument::from_plain("left right").unwrap(); let insertion=EmailPoint{offset:5,..document.first_point()};
        document.insert_image(&EmailSelection::caret(insertion),EmailImage{source:"cid:test".into(),alt:"picture".into(),width:Some(40),height:Some(30),align:EmailAlign::Left}).unwrap();
        let mut layout=EmailLayout::default();layout.arrange(&document,px(500.),window);
        assert_eq!(layout.lines.len(),1);assert_eq!(layout.images.len(),1);
        let image=&layout.images[0];assert_eq!(image.cell,0);assert_eq!(image.offset,5);assert_eq!(image.end,8);
        let before=layout.hit(image.bounds.origin+point(px(1.),px(15.))).unwrap();
        let after=layout.hit(image.bounds.origin+point(px(39.),px(15.))).unwrap();
        assert_eq!(before.offset,5);assert_eq!(after.offset,8);
        assert!(layout.lines[0].height>=px(30.));
    });
}

#[gpui::test]
fn rtl_inline_hits_keep_line_affinity_and_justified_boxes_follow_clusters(cx: &mut TestAppContext) {
    cx.update(crate::theme::Theme::init);
    let (_,cx)=cx.add_window_view(|window,cx|HtmlEmailEditor::new(EmailDocument::default(),window,cx));
    cx.update(|window,_| {
        let mut document=EmailDocument::from_plain("العربية العربية العربية العربية").unwrap();
        let insertion=EmailPoint{offset:15,..document.first_point()};
        document.insert_image(&EmailSelection::caret(insertion),EmailImage{source:"cid:rtl".into(),alt:"image".into(),width:Some(30),height:Some(25),align:EmailAlign::Left}).unwrap();
        document.set_alignment(&EmailSelection{anchor:document.first_point(),head:document.end_point()},EmailAlign::Justify).unwrap();
        let mut layout=EmailLayout::default();layout.arrange(&document,px(250.),window);
        let image=&layout.images[0];let (line_index,line)=layout.lines.iter().enumerate().find(|(_,line)|line.clusters.iter().any(|cluster|cluster.range.start==image.offset)).unwrap();
        let cluster=line.clusters.iter().find(|cluster|cluster.range.start==image.offset).unwrap();
        assert_eq!(image.bounds.origin.x,line.origin.x+cluster.x);
        let (left,affinity)=layout.hit_with_affinity(image.bounds.origin+point(px(1.),px(12.))).unwrap();
        assert_eq!(affinity,Some(line_index));assert_eq!(left.offset,if cluster.rtl{image.end}else{image.offset});
    });
}

#[gpui::test]
fn local_edit_updates_height_prefix_without_rebuilding_other_block_shapes(cx:&mut TestAppContext){
    cx.update(crate::theme::Theme::init);let (_,cx)=cx.add_window_view(|window,cx|HtmlEmailEditor::new(EmailDocument::default(),window,cx));
    cx.update(|window,_|{let mut document=EmailDocument::from_plain(&vec!["unchanged paragraph";1000].join("\n")).unwrap();let mut layout=EmailLayout::default();layout.arrange(&document,px(300.),window);layout.set_viewport(px(0.),px(100.));let before=layout.shape_count;document.replace(&EmailSelection::caret(document.first_point()),"local",&EmailStyle::default()).unwrap();layout.arrange(&document,px(300.),window);assert!(layout.shape_count-before<20);assert!(layout.lines.len()<20);let end=layout.caret(document.end_point()).unwrap();assert!(end.origin.y>px(100.));});
}
