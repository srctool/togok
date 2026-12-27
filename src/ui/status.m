#import <AppKit/AppKit.h>

// GPUI consumes the action on its next main-thread update, outside the menu loop.
@interface TogokStatusTarget : NSObject
@property NSUInteger pending;
@end

@implementation TogokStatusTarget
- (void)selectPage:(NSMenuItem *)item {
    self.pending = item.tag;
    [NSApp activateIgnoringOtherApps:YES];
    for (NSWindow *window in NSApp.windows) {
        if (window.canBecomeMainWindow) {
            if (window.miniaturized) [window deminiaturize:nil];
            [window makeKeyAndOrderFront:nil];
            break;
        }
    }
}
@end

static TogokStatusTarget *target;
static NSStatusItem *status;

NSUInteger togok_status_action(void) {
    NSUInteger action = target.pending;
    target.pending = 0;
    return action;
}

void togok_status_update(const char *const *labels, size_t count) {
    if (!count) {
        if (status) [NSStatusBar.systemStatusBar removeStatusItem:status];
        status = nil;
        target = nil;
        return;
    }
    if (!status) {
        target = [TogokStatusTarget new];
        status = [NSStatusBar.systemStatusBar statusItemWithLength:NSVariableStatusItemLength];
    }
    status.button.title = [NSString stringWithUTF8String:labels[0]];
    NSMenu *menu = [[NSMenu alloc] initWithTitle:@""];
    menu.autoenablesItems = NO;
    for (size_t i = 1; i < count; ++i) {
        if (i == 4) [menu addItem:NSMenuItem.separatorItem];
        NSString *title = [NSString stringWithUTF8String:labels[i]];
        NSMenuItem *item = [menu addItemWithTitle:title action:NULL keyEquivalent:@""];
        item.enabled = i >= 4;
        if (item.enabled) {
            item.target = target;
            item.action = @selector(selectPage:);
            item.tag = i - 3;
        }
    }
    status.menu = menu;
}
