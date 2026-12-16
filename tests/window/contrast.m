// The stripes are a separate window, never a texture sampled by the renderer.
// Only used by the visual regression check on a real display.
void bm_contrast(void) {
    NSWindow *pattern = [[NSWindow alloc] initWithContentRect:mainWindow.frame styleMask:NSWindowStyleMaskBorderless backing:NSBackingStoreBuffered defer:NO];
    pattern.ignoresMouseEvents = YES;
    NSRect rect = pattern.contentView.bounds;
    NSArray *colors = @[NSColor.systemIndigoColor,NSColor.systemOrangeColor,NSColor.systemTealColor,NSColor.systemBlueColor,NSColor.blackColor,NSColor.whiteColor];
    for (int i=0; i<18; i++){
        NSView *stripe=[[NSView alloc] initWithFrame:NSMakeRect(i*rect.size.width/18.,0,ceil(rect.size.width/18.),rect.size.height)];
        stripe.wantsLayer=YES;
        stripe.layer.backgroundColor=((NSColor*)colors[i%6]).CGColor;
        [pattern.contentView addSubview:stripe];
    }
    [mainWindow addChildWindow:pattern ordered:NSWindowBelow];
}

// Read properties back from the NSWindow, not the preferences that requested them.
int bm_test_window(int pinned) {
    NSWindowCollectionBehavior actual = mainWindow.collectionBehavior;
    NSWindowCollectionBehavior required = NSWindowCollectionBehaviorCanJoinAllSpaces |
        NSWindowCollectionBehaviorCanJoinAllApplications |
        NSWindowCollectionBehaviorFullScreenAuxiliary;
    BOOL flags = pinned ? (actual & required) == required : actual == regularBehavior;
    BOOL level = mainWindow.level == (pinned ? NSFloatingWindowLevel : regularLevel);
    BOOL check = windowPin.state == (pinned ? NSControlStateValueOn : NSControlStateValueOff)
        && statusPin.state == windowPin.state;
    fprintf(stderr,"AppKit level=%ld, flags=0x%lx, checked=%ld, visible=%d, activeSpace=%d\n",
        (long)mainWindow.level,(unsigned long)actual,(long)statusPin.state,
        mainWindow.visible,mainWindow.onActiveSpace);
    return flags && level && check && mainWindow.visible && !mainWindow.hidesOnDeactivate;
}
void bm_test_spaces(void) {
    watch(NSWorkspace.sharedWorkspace.notificationCenter,NSWorkspaceActiveSpaceDidChangeNotification,
          nil,^(NSNotification *n) {
        dispatch_after(dispatch_time(DISPATCH_TIME_NOW,450*NSEC_PER_MSEC),dispatch_get_main_queue(),^{
            fprintf(stderr,"Space changed, pinned window on new desktop: %d\n",
                bm_test_window(1) && mainWindow.onActiveSpace && visible());
        });
    });
}
