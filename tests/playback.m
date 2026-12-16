#import <AppKit/AppKit.h>
#import <MediaPlayer/MediaPlayer.h>
#import <AVFoundation/AVFoundation.h>
#include <assert.h>
extern void bm_init(void);
extern double bm_pos(void);
extern void bm_audio(int,double,const char*,long,const char*);
extern void bm_info(const char*,const char*,const char*,double);
extern void bm_visibility(int);
static int completed;
void bm_event(int code,double value,const char *data){
    if(code==23)completed++;
    if(code==24){fprintf(stderr,"playback failed\n");exit(1);}
}
static void run(double duration){
    [NSRunLoop.currentRunLoop runUntilDate:[NSDate dateWithTimeIntervalSinceNow:duration]];
}
int main(int argc,char **argv){
 @autoreleasepool {
    assert(argc==4);
    [NSApplication sharedApplication];[NSApp setActivationPolicy:NSApplicationActivationPolicyAccessory];
    NSWindow *w=[[NSWindow alloc]initWithContentRect:NSMakeRect(0,0,320,180) styleMask:NSWindowStyleMaskTitled backing:NSBackingStoreBuffered defer:NO];
    w.title=@"BETWEEN Music";[NSApp finishLaunching];bm_init();
    bm_visibility(0);
    for(int n=1;n<3;n++)bm_audio(n-1,0,[NSURL fileURLWithPath:@(argv[n])].absoluteString.UTF8String,n,"");
    bm_info("01","BETWEEN","Test",50);
    bm_audio(2,0,NULL,0,NULL);
    run(2);printf("position %.3f\n",bm_pos());assert(bm_pos()>.5);
    bm_audio(3,0,NULL,0,NULL);
    double before=bm_pos();run(.5);assert(fabs(bm_pos()-before)<.05);
    bm_audio(4,49,NULL,0,NULL);run(.5);
    printf("seek %.3f\n",bm_pos());assert(fabs(bm_pos()-49)<.1);
    bm_audio(2,0,NULL,0,NULL);run(2);
    printf("auto-advance end=%d position=%.3f\n",completed,bm_pos());assert(completed==1 && bm_pos()>.2);
    bm_audio(1,0,[NSURL fileURLWithPath:@(argv[3])].absoluteString.UTF8String,3,"");run(.6);
    bm_audio(8,0,NULL,0,NULL);run(.5);assert(bm_pos()>.1&&bm_pos()<1.);
    bm_info("03","BETWEEN","Test",50);
    assert([MPNowPlayingInfoCenter.defaultCenter.nowPlayingInfo[MPMediaItemPropertyTitle] isEqualToString:@"03"]);
    bm_audio(7,0,NULL,0,NULL);
    run(.25);
    puts("pass: pause, seek, autoplay, prefetch, next, Now Playing, stop");
 }
}
