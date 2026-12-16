#import <AppKit/AppKit.h>
#import <AVFoundation/AVFoundation.h>
#import <MediaPlayer/MediaPlayer.h>
#import <Security/Security.h>
#import <CoreAudio/CoreAudio.h>
#import <UniformTypeIdentifiers/UniformTypeIdentifiers.h>

extern void bm_event(int action, double value, const char *payload);
static void sendEvent(int command,double value,NSString *text){
    bm_event(command,value,text.UTF8String);
}
static NSString *str(const char *s){ return [NSString stringWithUTF8String:s] ?: @""; }
static NSDictionary *query(void){
    return @{(__bridge id)kSecClass:(__bridge id)kSecClassGenericPassword,
             (__bridge id)kSecAttrService:@"art.madebybetween.music.oauth",
             (__bridge id)kSecAttrAccount:@"Yandex Music"};
}
int bm_key(int action,const char *input,char **output) {
    @autoreleasepool {
        NSDictionary *q=query();
        if(action==2) {
            OSStatus r=SecItemDelete((__bridge CFDictionaryRef)q);
            return r==errSecItemNotFound ? 0:r;
        }
        NSMutableDictionary *fields=q.mutableCopy;
        if(action==1){
            NSDictionary *v=@{(__bridge id)kSecValueData:[NSData dataWithBytes:input length:strlen(input)],
                (__bridge id)kSecAttrAccessible:(__bridge id)kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly};
            OSStatus code=SecItemUpdate((__bridge CFDictionaryRef)q,(__bridge CFDictionaryRef)v);
            if(code!=errSecItemNotFound) return code;
            [fields addEntriesFromDictionary:v];
            return SecItemAdd((__bridge CFDictionaryRef)fields,NULL);
        }
        fields[(__bridge id)kSecReturnData]=@YES;
        CFTypeRef ref=NULL;
        OSStatus r=SecItemCopyMatching((__bridge CFDictionaryRef)fields,&ref);
        if(r==errSecItemNotFound) return 0;
        if(r!=0) return r;
        NSData *data=CFBridgingRelease(ref);
        *output=strndup(data.bytes,data.length);
        return 0;
    }
}
void bm_free(char *p){if(p){memset_s(p,strlen(p),0,strlen(p));free(p);}}
static NSWindow *mainWindow;
static NSStatusItem *statusItem;
static AVQueuePlayer *player;
static id timer;
static BOOL resumeAfterSleep,shouldPlay;
static NSMutableDictionary *metadata;
static NSMenuItem *musicShuffle,*statusShuffle;
static NSMenuItem *current,*toggle,*windowPin,*statusPin,*windowMini;
static NSWindowCollectionBehavior regularBehavior;
static NSWindowLevel regularLevel;
static NSSize afterFullScreen;
static BOOL pinnedAfterExit, activateAfterExit, requestedPin;
static NSMapTable<AVPlayerItem *,NSNumber *> *indices;
static BOOL visible(void) { return (mainWindow.occlusionState & NSWindowOcclusionStateVisible)!=0; }
static double seconds(void){double t=CMTimeGetSeconds(player.currentTime);return isfinite(t)?t:0;}
static void publish(void){
    if(!metadata) return;
    BOOL playing=player.rate>0;
    metadata[MPNowPlayingInfoPropertyElapsedPlaybackTime]=@(seconds());
    metadata[MPNowPlayingInfoPropertyPlaybackRate]=@(playing?1:0);
    MPNowPlayingInfoCenter *info=MPNowPlayingInfoCenter.defaultCenter;
    info.nowPlayingInfo=metadata;
    info.playbackState=playing?MPNowPlayingPlaybackStatePlaying:MPNowPlayingPlaybackStatePaused;
    toggle.title=shouldPlay?@"Пауза":@"Воспроизвести";
}
@interface BMControls : NSObject
@end
@implementation BMControls
-(void)press:(NSMenuItem*)sender {
    if(sender.tag==90){[NSApp hide:nil];return;}
    if(sender.tag==91){[mainWindow miniaturize:nil];return;}
    if(sender.tag>=92){
        id field=NSApp.keyWindow.firstResponder;
        if(sender.tag==93 && ![field isKindOfClass:NSTextView.class]){sendEvent(20,0,nil);return;}
        if([field isKindOfClass:NSTextView.class]){
            switch(sender.tag){case 92:[field cut:nil];break;case 93:[field copy:nil];break;case 94:[field paste:nil];break;case 95:[field selectAll:nil];break;}
        }
        return;
    }
    sendEvent((int)sender.tag,0,nil);
}
-(void)observeValueForKeyPath:(NSString*)key ofObject:(id)object change:(NSDictionary*)change context:(void*)context{
    if([key isEqualToString:@"status"]){
        AVPlayerItem *item=object;
        if(item.status==AVPlayerItemStatusFailed && item==player.currentItem){
            fprintf(stderr,"AVFoundation status %ld\n",(long)item.error.code);
            sendEvent(24,[indices objectForKey:item].doubleValue,nil);
        }
    }else if([key isEqualToString:@"timeControlStatus"]){
        publish();
        if(player.timeControlStatus==AVPlayerTimeControlStatusPlaying && player.currentItem)
            sendEvent(26,[indices objectForKey:player.currentItem].doubleValue,nil);
    }else if([key isEqualToString:@"currentItem"]){
        AVPlayerItem *old=change[NSKeyValueChangeOldKey];
        if([old isKindOfClass:AVPlayerItem.class]) [old removeObserver:self forKeyPath:@"status"];
        if(player.currentItem) [player.currentItem addObserver:self forKeyPath:@"status" options:NSKeyValueObservingOptionInitial context:NULL];
    }
}
@end
static BMControls *handler;
static NSMenuItem *item(NSMenu *menu,NSString *title,int tag,NSString *key){
    NSMenuItem *i=[menu addItemWithTitle:title action:@selector(press:) keyEquivalent:key];
    i.target=handler; i.tag=tag;return i;
}
static void bindMedia(MPRemoteCommand *command,int tag){
    command.enabled=YES;
    [command addTargetWithHandler:^MPRemoteCommandHandlerStatus(MPRemoteCommandEvent *event){
        double t=tag==6?[(MPChangePlaybackPositionCommandEvent*)event positionTime]:0;
        sendEvent(tag,t,nil);
        return MPRemoteCommandHandlerStatusSuccess;
    }];
}
void bm_visibility(int show){
    if(show){[NSApp activateIgnoringOtherApps:YES];[mainWindow makeKeyAndOrderFront:nil];}
    else [mainWindow orderOut:nil];
}
// Use the system floating level. System alerts and other protected windows
// retain their higher levels. Restore the original GPUI behavior on unpin.
static void applyPin(BOOL pin) {
    requestedPin = pin;
    if (mainWindow.styleMask & NSWindowStyleMaskFullScreen) return;
    NSWindowCollectionBehavior behavior = regularBehavior;
    if (pin) {
        behavior = NSWindowCollectionBehaviorCanJoinAllSpaces |
                   NSWindowCollectionBehaviorCanJoinAllApplications |
                   NSWindowCollectionBehaviorFullScreenAuxiliary |
                   NSWindowCollectionBehaviorStationary |
                   NSWindowCollectionBehaviorIgnoresCycle;
    }
    mainWindow.collectionBehavior = behavior;
    mainWindow.level = pin ? NSFloatingWindowLevel : regularLevel;
    mainWindow.hidesOnDeactivate = NO;
    windowPin.state = statusPin.state = pin ? NSControlStateValueOn : NSControlStateValueOff;
    if (pin && mainWindow.visible && !mainWindow.miniaturized && !NSApp.hidden) {
        [mainWindow orderFrontRegardless];
    }
}
void bm_shuffle(int enabled) {
    musicShuffle.state=statusShuffle.state=enabled ? NSControlStateValueOn : NSControlStateValueOff;
}
void bm_pin(int pin, int miniPinned) {
    windowMini.title = miniPinned ? @"Мини-плеер на всех рабочих столах" : @"Мини-плеер";
    applyPin(pin);
}
// Set the collection behavior before bringing a hidden window forward.
// Otherwise macOS may switch to the Space the main window was last on.
void bm_resize(double width, double height, int pin, int activate) {
    dispatch_async(dispatch_get_main_queue(), ^{
        if (mainWindow.styleMask & NSWindowStyleMaskFullScreen) {
            BOOL pending = afterFullScreen.width > 0;
            afterFullScreen = NSMakeSize(width, height);
            pinnedAfterExit = pin;
            activateAfterExit = activate;
            if (!pending) [mainWindow toggleFullScreen:nil];
            return;
        }
        applyPin(pin);
        NSRect f = mainWindow.frame;
        f.origin.y += f.size.height - height;
        f.size = NSMakeSize(width, height);
        NSScreen *display = mainWindow.screen ?: NSScreen.mainScreen;
        NSRect screen = display.visibleFrame;
        f.origin.x = MAX(screen.origin.x, MIN(f.origin.x, NSMaxX(screen)-width));
        f.origin.y = MAX(screen.origin.y, MIN(f.origin.y, NSMaxY(screen)-height));
        BOOL animate = mainWindow.visible && !mainWindow.miniaturized &&
            !NSWorkspace.sharedWorkspace.accessibilityDisplayShouldReduceMotion;
        [mainWindow setFrame:f display:YES animate:animate];
        if (NSApp.hidden) [NSApp unhideWithoutActivation];
        if (mainWindow.miniaturized) [mainWindow deminiaturize:nil];
        if (activate) bm_visibility(1);
        else [mainWindow orderFrontRegardless];
    });
}
static void watch(NSNotificationCenter *center,NSString *key,id object,void(^block)(NSNotification*)){
    [center addObserverForName:key object:object queue:NSOperationQueue.mainQueue usingBlock:block];
}
static void startEngine(void){
    if(player) return;
    indices=[NSMapTable weakToStrongObjectsMapTable];
    player=[AVQueuePlayer new];
    player.actionAtItemEnd=AVPlayerActionAtItemEndAdvance;
    [player addObserver:handler forKeyPath:@"currentItem" options:NSKeyValueObservingOptionOld context:NULL];
    [player addObserver:handler forKeyPath:@"timeControlStatus" options:0 context:NULL];
    NSNotificationCenter *nc=NSNotificationCenter.defaultCenter;
    watch(nc,AVPlayerItemDidPlayToEndTimeNotification,nil,^(NSNotification *note){
        NSNumber *n=[indices objectForKey:note.object]; if(n)sendEvent(23,n.doubleValue,nil);
    });
    watch(nc,AVPlayerItemFailedToPlayToEndTimeNotification,nil,^(NSNotification *note){
        NSNumber *n=[indices objectForKey:note.object];if(n)sendEvent(24,n.doubleValue,nil);
    });
    watch(nc,AVPlayerItemPlaybackStalledNotification,nil,^(NSNotification *note){
        if(player.currentItem==note.object && shouldPlay)[player play];
    });
    timer=[player addPeriodicTimeObserverForInterval:CMTimeMake(1,2) queue:dispatch_get_main_queue() usingBlock:^(CMTime t){
        if(visible() && player.currentItem)sendEvent(22,seconds(),nil);
    }];
    MPRemoteCommandCenter *remote=MPRemoteCommandCenter.sharedCommandCenter;
    bindMedia(remote.playCommand,1); bindMedia(remote.pauseCommand,2);bindMedia(remote.togglePlayPauseCommand,3);
    bindMedia(remote.previousTrackCommand,4);bindMedia(remote.nextTrackCommand,5);bindMedia(remote.changePlaybackPositionCommand,6);
    AudioObjectPropertyAddress route={kAudioHardwarePropertyDefaultOutputDevice,kAudioObjectPropertyScopeGlobal,kAudioObjectPropertyElementMain};
    AudioObjectAddPropertyListenerBlock(kAudioObjectSystemObject,&route,dispatch_get_main_queue(),^(UInt32 n,const AudioObjectPropertyAddress *a){
        if(shouldPlay && player.currentItem) [player play];
    });
}
static NSView *backdrop, *controlsGlass;
int bm_glass(void) {
#if __MAC_OS_X_VERSION_MAX_ALLOWED >= 260000
    if (@available(macOS 26.0, *)) return 1;
#endif
    return 0;
}
int bm_opaque(void) {
    return NSWorkspace.sharedWorkspace.accessibilityDisplayShouldReduceTransparency;
}
// Keep GPUI's Metal view and first responder intact. Only the material is composited
// behind it, so controls, text, and album artwork retain full opacity.
void bm_material(int mode) {
    [controlsGlass removeFromSuperview];
    controlsGlass=nil;
    [backdrop removeFromSuperview];
    backdrop = nil;
    if (!mode) return;
    NSView *host = mainWindow.contentView;
    mainWindow.opaque = NO;
    mainWindow.backgroundColor = NSColor.clearColor;
    if (mode == 1) return;
#if __MAC_OS_X_VERSION_MAX_ALLOWED >= 260000
    if (@available(macOS 26.0, *)) {
        NSGlassEffectView *glass = [[NSGlassEffectView alloc] initWithFrame:host.bounds];
        glass.style = mode == 3 ? NSGlassEffectViewStyleClear : NSGlassEffectViewStyleRegular;
        glass.cornerRadius = 18;
        glass.autoresizingMask = NSViewWidthSizable | NSViewHeightSizable;
        glass.contentView = [[NSView alloc] initWithFrame:glass.bounds];
        [host addSubview:glass positioned:NSWindowBelow relativeTo:nil];
        backdrop = glass;
    }
#endif
}
// Convert GPUI top-left coordinates to the AppKit coordinate system.
void bm_controls(double x, double y, double w, double h) {
#if __MAC_OS_X_VERSION_MAX_ALLOWED >= 260000
    if (@available(macOS 26.0, *)) {
        if (!backdrop) return;
        if (!w || !h) {controlsGlass.hidden=YES;return;}
        NSView *host=mainWindow.contentView;
        NSRect box=NSMakeRect(x,host.isFlipped ? y : NSHeight(host.bounds)-y-h,w,h);
        if (!controlsGlass) {
            NSGlassEffectView *glass=[[NSGlassEffectView alloc] initWithFrame:box];
            glass.style=NSGlassEffectViewStyleRegular;
            glass.contentView=[[NSView alloc] initWithFrame:glass.bounds];
            [host addSubview:glass positioned:NSWindowAbove relativeTo:backdrop];
            controlsGlass=glass;
        }
        if (!NSEqualRects(controlsGlass.frame,box)) controlsGlass.frame=box;
        NSGlassEffectView *glass=(NSGlassEffectView*)controlsGlass;
        if (glass.cornerRadius!=h/2) glass.cornerRadius=h/2;
        if (glass.hidden) glass.hidden=NO;
    }
#endif
}
void bm_init(void) {
    handler=[BMControls new];
    for(NSWindow *w in NSApp.windows) if([w.title isEqualToString:@"BETWEEN Music"]){mainWindow=w;break;}
    if(!mainWindow) mainWindow=NSApp.keyWindow ?: NSApp.windows.firstObject;
    mainWindow.appearance=[NSAppearance appearanceNamed:NSAppearanceNameDarkAqua];
    mainWindow.titleVisibility=NSWindowTitleHidden;
    mainWindow.titlebarSeparatorStyle=NSTitlebarSeparatorStyleNone;
    mainWindow.tabbingMode=NSWindowTabbingModeDisallowed;
    mainWindow.releasedWhenClosed=NO;
    regularBehavior=mainWindow.collectionBehavior;
    regularLevel=mainWindow.level;
    watch(NSNotificationCenter.defaultCenter,NSWindowDidExitFullScreenNotification,mainWindow,^(NSNotification *note){
        if (afterFullScreen.width > 0) {
            NSSize size=afterFullScreen;
            afterFullScreen=NSZeroSize;
            bm_resize(size.width,size.height,pinnedAfterExit,activateAfterExit);
        } else {
            applyPin(requestedPin);
        }
    });
    if([NSBundle.mainBundle.bundleIdentifier isEqualToString:@"art.madebybetween.music"])
        mainWindow.frameAutosaveName=@"BetweenWindow";
    statusItem=[NSStatusBar.systemStatusBar statusItemWithLength:NSVariableStatusItemLength];
    statusItem.button.image=[NSImage imageWithSystemSymbolName:@"waveform.circle.fill" accessibilityDescription:@"BETWEEN Music"];
    NSMenu *m=[NSMenu new]; statusItem.menu=m;
    current=[m addItemWithTitle:@"BETWEEN Music" action:NULL keyEquivalent:@""];
    [m addItem:NSMenuItem.separatorItem];
    toggle=item(m,@"Воспроизвести",3,@"");item(m,@"Дальше",5,@"");item(m,@"Назад",4,@"");
    item(m,@"Мне нравится",10,@"");
    statusShuffle=item(m,@"Вперемешку",36,@"");
    [m addItem:NSMenuItem.separatorItem];item(m,@"Открыть окно",7,@"");item(m,@"Мини-плеер на всех рабочих столах",29,@"");
    statusPin=item(m,@"Поверх окон на всех рабочих столах",17,@"");
    [m addItem:NSMenuItem.separatorItem];item(m,@"Завершить",9,@"q");
    NSMenu *bar=[NSMenu new];NSApp.mainMenu=bar;
    NSMenu *app=[NSMenu new];[bar addItemWithTitle:@"" action:NULL keyEquivalent:@""].submenu=app;
    item(app,@"BETWEEN Music",7,@"");
    item(app,@"Оформление…",21,@",");
    item(app,@"Скрыть",90,@"h"); item(app,@"Завершить",9,@"q");
    NSMenu *music=[[NSMenu alloc]initWithTitle:@"Музыка"];[bar addItemWithTitle:@"" action:NULL keyEquivalent:@""].submenu=music;
    item(music,@"Поиск",11,@"f");item(music,@"Открыть аудиофайлы…",12,@"o");item(music,@"Обновить коллекцию",13,@"r");
    [music addItem:NSMenuItem.separatorItem]; item(music,@"Назад",4,[NSString stringWithFormat:@"%C",(unichar)NSLeftArrowFunctionKey]);
    item(music,@"Дальше",5,[NSString stringWithFormat:@"%C",(unichar)NSRightArrowFunctionKey]);
    musicShuffle=item(music,@"Вперемешку",36,@"s");
    item(music,@"Мне нравится",10,@"l");item(music,@"Очередь",14,@"j");
    NSMenu *window=[[NSMenu alloc]initWithTitle:@"Окно"];[bar addItemWithTitle:@"" action:NULL keyEquivalent:@""].submenu=window;
    item(window,@"Полный размер",15,@"1");item(window,@"Компактный вид",16,@"2");windowMini=item(window,@"Мини-плеер",8,@"3");
    windowPin=item(window,@"Поверх окон на всех рабочих столах",17,@"p");
    item(window,@"Закрыть окно",18,@"w");
    item(window,@"Свернуть",91,@"m");
    NSMenu *edit=[[NSMenu alloc]initWithTitle:@"Правка"];[bar addItemWithTitle:@"" action:NULL keyEquivalent:@""].submenu=edit;
    item(edit,@"Вырезать",92,@"x");
    item(edit,@"Копировать",93,@"c");
    item(edit,@"Вставить",94,@"v");
    item(edit,@"Выбрать всё",95,@"a");
    NSNotificationCenter *workspace=NSWorkspace.sharedWorkspace.notificationCenter;
    watch(workspace,NSWorkspaceAccessibilityDisplayOptionsDidChangeNotification,nil,^(NSNotification *n){
        sendEvent(28,0,nil);
    });
    watch(workspace,NSWorkspaceWillSleepNotification,nil,^(NSNotification *n){
        resumeAfterSleep=shouldPlay; [player pause];sendEvent(27,seconds(),nil);
    });
    watch(workspace,NSWorkspaceDidWakeNotification,nil,^(NSNotification *n){
        if(resumeAfterSleep && shouldPlay) [player play];resumeAfterSleep=NO;
    });
    watch(NSNotificationCenter.defaultCenter,NSWindowDidChangeOcclusionStateNotification,mainWindow,^(NSNotification *n){
        if(visible() && player.currentItem)sendEvent(22,seconds(),nil);
    });
}
static AVPlayerItem *makeItem(NSURL *url,const char *mime) {
    NSDictionary *options=mime && mime[0] ? @{AVURLAssetOverrideMIMETypeKey:str(mime)}:nil;
    AVURLAsset *asset=[AVURLAsset URLAssetWithURL:url options:options];
    AVPlayerItem *item=[AVPlayerItem playerItemWithAsset:asset];
    item.preferredForwardBufferDuration=6;
    return item;
}
// Silent real playback probe for --check-service. A URL alone does not prove decodability.
int bm_probe(const char *url,const char *mime){
    @autoreleasepool {
        AVPlayerItem *i=makeItem([NSURL URLWithString:str(url)],mime);
        AVPlayer *p=[AVPlayer playerWithPlayerItem:i];
        p.muted=YES;
        [p play];
        NSDate *deadline=[NSDate dateWithTimeIntervalSinceNow:15];
        int status=-1;
        while(deadline.timeIntervalSinceNow>0) {
            [NSRunLoop.currentRunLoop runUntilDate:[NSDate dateWithTimeIntervalSinceNow:0.04]];
            if(i.status==AVPlayerItemStatusFailed){status=(int)i.error.code;break;}
            if(CMTimeGetSeconds(p.currentTime)>0.6){status=1;break;}
        }
        [p pause];[p replaceCurrentItemWithPlayerItem:nil];return status;
    }
}
void bm_audio(int cmd,double arg,const char *url,long serial,const char *mime){
    if(cmd==0 || cmd==1){
        startEngine();
        if(cmd==0){ shouldPlay=NO; [player pause];[player removeAllItems]; }
        NSURL *u=[NSURL URLWithString:str(url)];
        if(!u){sendEvent(24,serial,nil);return;}
        AVPlayerItem *i=makeItem(u,mime);
        [indices setObject:@(serial) forKey:i];
        if([player canInsertItem:i afterItem:player.items.lastObject]){
            [player insertItem:i afterItem:player.items.lastObject];
            if(cmd==0) player.volume=arg;
        }else sendEvent(24,serial,nil);
    }else if(cmd==2){shouldPlay=YES;[player play];}
    else if(cmd==3){shouldPlay=NO;[player pause];}
    else if(cmd==4){[player seekToTime:CMTimeMakeWithSeconds(arg,600) toleranceBefore:kCMTimeZero toleranceAfter:kCMTimeZero completionHandler:^(BOOL ok){publish();}];}
    else if(cmd==5){player.volume=arg;return;}
    else if(cmd==6){for(AVPlayerItem *i in player.items) if(i!=player.currentItem)[player removeItem:i];}
    else if(cmd==7){shouldPlay=NO;[player pause];[player removeAllItems];metadata=nil;current.title=@"BETWEEN Music";toggle.title=@"Воспроизвести";if(player){MPNowPlayingInfoCenter.defaultCenter.nowPlayingInfo=nil;MPNowPlayingInfoCenter.defaultCenter.playbackState=MPNowPlayingPlaybackStateStopped;}}
    else if(cmd==8)[player advanceToNextItem];
    publish();
}
double bm_pos(void){return seconds();}
void bm_info(const char *title,const char *artist,const char *album,double duration){
    metadata=[@{MPMediaItemPropertyTitle:str(title),MPMediaItemPropertyArtist:str(artist),MPMediaItemPropertyAlbumTitle:str(album),MPMediaItemPropertyPlaybackDuration:@(duration)} mutableCopy];
    current.title=[NSString stringWithFormat:@"%@   %@",str(title),str(artist)];
    publish();
}
void bm_art(const void *bytes,long len){
    NSImage *image=[[NSImage alloc]initWithData:[NSData dataWithBytes:bytes length:len]];
    if(image && metadata){metadata[MPMediaItemPropertyArtwork]=[[MPMediaItemArtwork alloc]initWithBoundsSize:image.size requestHandler:^NSImage*(CGSize size){return image;}];publish();}
}
void bm_prompt(int tag,const char *title,const char *value,const char *ok){
    bm_visibility(1);
    NSAlert *a=[NSAlert new];a.messageText=str(title);
    NSTextField *field;
    if(tag==30) field=[[NSSearchField alloc]initWithFrame:NSMakeRect(0,0,340,28)];
    else if(tag==31||tag==32)field=[[NSTextField alloc]initWithFrame:NSMakeRect(0,0,320,24)];
    if(field){
        field.placeholderString=tag==30?@"Трек, альбом, плейлист или артист":@"Название";
        field.stringValue=str(value);
        a.accessoryView=field;a.window.initialFirstResponder=field;
    }else a.informativeText=str(value);
    NSButton *yes=[a addButtonWithTitle:str(ok)];yes.hasDestructiveAction=tag==33||tag==34;
    [a addButtonWithTitle:@"Отмена"];
    [a beginSheetModalForWindow:mainWindow completionHandler:^(NSModalResponse result){
        if(result==NSAlertFirstButtonReturn)sendEvent(tag,0,field.stringValue ?: @"");
    }];
}
void bm_files(void){
    bm_visibility(1);
    NSOpenPanel *panel=NSOpenPanel.openPanel;
    panel.allowedContentTypes=@[UTTypeAudio];panel.allowsMultipleSelection=YES;
    [panel beginSheetModalForWindow:mainWindow completionHandler:^(NSModalResponse r){
        if(r!=NSModalResponseOK)return;
        NSArray *urls=panel.URLs;
        dispatch_async(dispatch_get_global_queue(QOS_CLASS_USER_INITIATED,0),^{
            @autoreleasepool {
                NSMutableArray *results=[NSMutableArray array];
                for(NSURL *url in urls){
                    AVURLAsset *asset=[AVURLAsset URLAssetWithURL:url options:nil];
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Wdeprecated-declarations"
                    double time=CMTimeGetSeconds(asset.duration);
                    if(!isfinite(time)||time<=0) continue;
                    NSMutableDictionary *track=[@{@"id":url.absoluteString,@"title":url.lastPathComponent.stringByDeletingPathExtension,@"durationMs":@((long)(time*1000))}mutableCopy];
                    for(AVMetadataItem *i in asset.commonMetadata){
                        if(!i.stringValue.length)continue;
                        if([i.commonKey isEqual:AVMetadataCommonKeyArtist]) track[@"artists"]=@[@{@"name":i.stringValue}];
                        if([i.commonKey isEqual:AVMetadataCommonKeyTitle]) track[@"title"]=i.stringValue;
                        if([i.commonKey isEqual:AVMetadataCommonKeyAlbumName]) track[@"albums"]=@[@{@"title":i.stringValue}];
                    }
#pragma clang diagnostic pop
                    [results addObject:track];
                }
                sendEvent(35,0,[[NSString alloc]initWithData:[NSJSONSerialization dataWithJSONObject:results options:0 error:nil] encoding:NSUTF8StringEncoding]);
            }
        });
    }];
}
void bm_symbol(const char *name,int active,void (*receive)(const void *,long)){
    @autoreleasepool{
        NSImage *i=[NSImage imageWithSystemSymbolName:str(name) accessibilityDescription:nil];
        if(!i)return;
        NSImageSymbolConfiguration *config=[NSImageSymbolConfiguration configurationWithPointSize:32 weight:NSFontWeightMedium];
        i=[i imageWithSymbolConfiguration:config];
        NSBitmapImageRep *rep=[[NSBitmapImageRep alloc]initWithBitmapDataPlanes:NULL pixelsWide:64 pixelsHigh:64 bitsPerSample:8 samplesPerPixel:4 hasAlpha:YES isPlanar:NO colorSpaceName:NSDeviceRGBColorSpace bytesPerRow:0 bitsPerPixel:0];
        [NSGraphicsContext saveGraphicsState];
        NSGraphicsContext.currentContext=[NSGraphicsContext graphicsContextWithBitmapImageRep:rep];
        CGFloat scale=56/MAX(i.size.width,i.size.height);
        CGFloat w=i.size.width*scale,h=i.size.height*scale;
        [i drawInRect:NSMakeRect((64-w)/2,(64-h)/2,w,h)];
        [(active==2?[NSColor colorWithWhite:0.055 alpha:1]:(active?[NSColor colorWithSRGBRed:((active>>16)&255)/255.0 green:((active>>8)&255)/255.0 blue:(active&255)/255.0 alpha:1]:[NSColor colorWithWhite:0.94 alpha:1])) setFill];
        NSRectFillUsingOperation(NSMakeRect(0,0,64,64),NSCompositingOperationSourceIn);
        [NSGraphicsContext restoreGraphicsState];
        NSData *d=[rep representationUsingType:NSBitmapImageFileTypePNG properties:@{}];
        receive(d.bytes,d.length);
    }
}
void bm_menu(int flags){
    NSPoint pt=NSEvent.mouseLocation;
    dispatch_async(dispatch_get_main_queue(),^{
        NSMenu *m=[NSMenu new];
        if(flags&1)item(m,@"Перейти к артисту",40,@"");
        if(flags&2)item(m,@"Открыть альбом",41,@"");
        if(m.numberOfItems)[m addItem:NSMenuItem.separatorItem];
        item(m,@"Воспроизвести следующим",42,@"");
        item(m,@"В конец очереди",43,@"");
        item(m,@"Добавить в плейлист…",44,@"");
        if(flags&4){[m addItem:NSMenuItem.separatorItem];item(m,@"Убрать из плейлиста",45,@"");}
        [m popUpMenuPositioningItem:nil atLocation:pt inView:nil];
    });
}
int bm_reduced(void){return NSWorkspace.sharedWorkspace.accessibilityDisplayShouldReduceMotion;}
// A single small album sample supplies the background tint of the listening view.
unsigned int bm_tint(const void *bytes,long len){
    @autoreleasepool{
        NSImage *image=[[NSImage alloc]initWithData:[NSData dataWithBytes:bytes length:len]];
        CGImageRef cg=[image CGImageForProposedRect:NULL context:nil hints:nil];
        if(!cg)return 0x141416;
        unsigned char samples[8*8*4]={0};
        CGColorSpaceRef space=CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
        CGContextRef ctx=CGBitmapContextCreate(samples,8,8,8,32,space,kCGImageAlphaPremultipliedLast|kCGBitmapByteOrder32Big);
        CGColorSpaceRelease(space);
        if(!ctx)return 0x141416;
        CGContextSetInterpolationQuality(ctx,kCGInterpolationMedium);
        CGContextDrawImage(ctx,CGRectMake(0,0,8,8),cg);
        CGContextRelease(ctx);
        double r=0,g=0,b=0,n=0;
        for(int i=0;i<256;i+=4){
            int h=MAX(samples[i],MAX(samples[i+1],samples[i+2]));
            int l=MIN(samples[i],MIN(samples[i+1],samples[i+2]));
            double weight=1.+(h-l)*(h-l)/200.;
            r+=samples[i]*weight;g+=samples[i+1]*weight;b+=samples[i+2]*weight;n+=weight;
        }
        double low=MIN(r,MIN(g,b))*.74;
        return ((13+(int)((r-low)*.19/n))<<16)|((13+(int)((g-low)*.19/n))<<8)|(16+(int)((b-low)*.19/n));
    }
}
#ifdef BETWEEN_WINDOW_TEST
#include "../tests/window/contrast.m"
#endif
