// The iPhone and iPad shell: one web view showing the app's pages, with calls
// passed on to the Rust core (mobile/core/tansu.h). Nothing here knows about
// notebooks.

#import <QuickLook/QuickLook.h>
#import <UIKit/UIKit.h>
#import <WebKit/WebKit.h>

#include "tansu.h"

static NSString *const kScheme = @"tansu";
static TansuPhone *phone;

static UIColor *paper(BOOL dark) {
  return dark ? [UIColor colorWithRed:0x0b / 255.0 green:0x16 / 255.0 blue:0x22 / 255.0 alpha:1]
              : [UIColor colorWithRed:0xfa / 255.0 green:0xf8 / 255.0 blue:0xf3 / 255.0 alpha:1];
}

// ---- The core ----

/// A folder of ours, made if needed and kept out of iCloud backups.
static NSString *folder(NSSearchPathDirectory base, NSString *name) {
  NSString *root = NSSearchPathForDirectoriesInDomains(base, NSUserDomainMask, YES).firstObject;
  NSURL *url = [NSURL fileURLWithPath:[root stringByAppendingPathComponent:name] isDirectory:YES];
  [NSFileManager.defaultManager createDirectoryAtURL:url
                         withIntermediateDirectories:YES
                                          attributes:nil
                                               error:nil];
  [url setResourceValue:@YES forKey:NSURLIsExcludedFromBackupKey error:nil];
  return url.path;
}

static NSString *take(char *text) {
  if (!text) return nil;
  NSString *s = [NSString stringWithUTF8String:text];
  tansu_free_text(text);
  return s;
}

// ---- The one screen ----

@interface Screen : UIViewController <WKURLSchemeHandler,
                                      WKScriptMessageHandlerWithReply,
                                      WKNavigationDelegate,
                                      QLPreviewControllerDataSource>
@end

@implementation Screen {
  WKWebView *_web;
  NSHashTable *_loading;  // requests the page still wants an answer to
  NSURL *_preview;
  CGFloat _keyboard;
  BOOL _dark;
}

- (void)viewDidLoad {
  [super viewDidLoad];
  _loading = [NSHashTable hashTableWithOptions:NSPointerFunctionsObjectPointerPersonality];
  _dark = [NSUserDefaults.standardUserDefaults boolForKey:@"dark"];

  WKWebViewConfiguration *config = [WKWebViewConfiguration new];
  [config setURLSchemeHandler:self forURLScheme:kScheme];
  [config.userContentController addScriptMessageHandlerWithReply:self
                                                    contentWorld:WKContentWorld.pageWorld
                                                            name:@"tansu"];
  _web = [[WKWebView alloc] initWithFrame:self.view.bounds configuration:config];
  _web.navigationDelegate = self;
  _web.opaque = NO;
  _web.scrollView.bounces = NO;
  // The page keeps clear of the notch by itself.
  _web.scrollView.contentInsetAdjustmentBehavior = UIScrollViewContentInsetAdjustmentNever;
  [self.view addSubview:_web];
  [self paint];

  [NSNotificationCenter.defaultCenter addObserver:self
                                         selector:@selector(keyboard:)
                                             name:UIKeyboardWillChangeFrameNotification
                                           object:nil];
  [self load];
}

- (void)load {
  NSURL *home = [NSURL URLWithString:[kScheme stringByAppendingString:@"://app/"]];
  [_web loadRequest:[NSURLRequest requestWithURL:home]];
}

- (void)paint {
  self.view.backgroundColor = paper(_dark);
  _web.backgroundColor = paper(_dark);
  self.overrideUserInterfaceStyle = _dark ? UIUserInterfaceStyleDark : UIUserInterfaceStyleLight;
  [self setNeedsStatusBarAppearanceUpdate];
}

- (UIStatusBarStyle)preferredStatusBarStyle {
  return _dark ? UIStatusBarStyleLightContent : UIStatusBarStyleDarkContent;
}

/// The page ends where the keyboard starts, so the cursor stays in view.
- (void)viewDidLayoutSubviews {
  [super viewDidLayoutSubviews];
  CGRect box = self.view.bounds;
  box.size.height -= _keyboard;
  _web.frame = box;
}

- (void)keyboard:(NSNotification *)note {
  CGRect end = [note.userInfo[UIKeyboardFrameEndUserInfoKey] CGRectValue];
  end = [self.view convertRect:end fromView:nil];
  _keyboard = MAX(0, CGRectGetMaxY(self.view.bounds) - CGRectGetMinY(end));
  // A floating iPad keyboard covers nothing in particular.
  if (end.size.width < self.view.bounds.size.width) _keyboard = 0;
  [self.view setNeedsLayout];
}

// ---- Pages and vault files ----

- (void)webView:(WKWebView *)web startURLSchemeTask:(id<WKURLSchemeTask>)task {
  [_loading addObject:task];
  NSURL *url = task.request.URL;
  NSString *path = url.path.length > 1 ? [url.path substringFromIndex:1] : @"";
  dispatch_async(dispatch_get_global_queue(QOS_CLASS_USER_INITIATED, 0), ^{
    TansuFile file = {0};
    BOOL found = tansu_file(phone, path.UTF8String, &file);
    NSMutableDictionary *headers = [@{@"Cache-Control" : @"no-cache"} mutableCopy];
    NSData *body = NSData.data;
    if (found) {
      body = [NSData dataWithBytes:file.data length:file.len];
      headers[@"Content-Type"] = @(file.mime);
      headers[@"Content-Security-Policy"] = @(file.policy);
      tansu_free_file(&file);
    }
    headers[@"Content-Length"] = @(body.length).stringValue;
    NSHTTPURLResponse *reply = [[NSHTTPURLResponse alloc] initWithURL:url
                                                           statusCode:found ? 200 : 404
                                                          HTTPVersion:@"HTTP/1.1"
                                                         headerFields:headers];
    dispatch_async(dispatch_get_main_queue(), ^{
      // Answering a request that was given up is an error.
      if (![self->_loading containsObject:task]) return;
      [self->_loading removeObject:task];
      [task didReceiveResponse:reply];
      [task didReceiveData:body];
      [task didFinish];
    });
  });
}

- (void)webView:(WKWebView *)web stopURLSchemeTask:(id<WKURLSchemeTask>)task {
  [_loading removeObject:task];
}

/// Only our own pages open here; web links go to the browser.
- (void)webView:(WKWebView *)web
    decidePolicyForNavigationAction:(WKNavigationAction *)action
                    decisionHandler:(void (^)(WKNavigationActionPolicy))decide {
  NSURL *url = action.request.URL;
  BOOL ours = [url.scheme isEqualToString:kScheme] || [url.scheme isEqualToString:@"about"] ||
              [url.scheme isEqualToString:@"blob"];
  if (!ours && action.navigationType == WKNavigationTypeLinkActivated) {
    [UIApplication.sharedApplication openURL:url options:@{} completionHandler:nil];
  }
  decide(ours ? WKNavigationActionPolicyAllow : WKNavigationActionPolicyCancel);
}

/// iOS may stop the page's process while the app is in the background.
- (void)webViewWebContentProcessDidTerminate:(WKWebView *)web {
  [self load];
}

// ---- Calls from the page (mobile/host/ios.js) ----

- (void)userContentController:(WKUserContentController *)controller
      didReceiveScriptMessage:(WKScriptMessage *)message
                 replyHandler:(void (^)(id, NSString *))reply {
  NSArray *words = message.body;
  BOOL ours = message.frameInfo.isMainFrame &&
              [message.frameInfo.securityOrigin.protocol isEqualToString:kScheme];
  if (!ours || ![words isKindOfClass:NSArray.class] || words.count != 3) {
    reply(nil, @"not allowed");
    return;
  }
  for (id w in words) {
    if (![w isKindOfClass:NSString.class]) {
      reply(nil, @"not allowed");
      return;
    }
  }
  NSString *what = words[0], *first = words[1], *second = words[2];
  if ([what isEqualToString:@"call"]) {
    // One call is always waiting for events, so each gets its own thread.
    dispatch_async(dispatch_get_global_queue(QOS_CLASS_USER_INITIATED, 0), ^{
      NSString *answer = take(tansu_call(phone, first.UTF8String, second.UTF8String));
      dispatch_async(dispatch_get_main_queue(), ^{
        reply(answer, answer ? nil : @"no answer");
      });
    });
    return;
  }
  if ([what isEqualToString:@"theme"]) {
    _dark = [first isEqualToString:@"dark"];
    [NSUserDefaults.standardUserDefaults setBool:_dark forKey:@"dark"];
    [self paint];
  } else if ([what isEqualToString:@"copy"]) {
    UIPasteboard.generalPasteboard.string = first;
  } else if ([what isEqualToString:@"open"]) {
    NSString *path = take(tansu_path(phone, first.UTF8String));
    if (path) {
      _preview = [NSURL fileURLWithPath:path];
      QLPreviewController *viewer = [QLPreviewController new];
      viewer.dataSource = self;
      [self presentViewController:viewer animated:YES completion:nil];
    }
  }
  reply(@YES, nil);
}

- (NSInteger)numberOfPreviewItemsInPreviewController:(QLPreviewController *)viewer {
  return 1;
}

- (id<QLPreviewItem>)previewController:(QLPreviewController *)viewer
                    previewItemAtIndex:(NSInteger)index {
  return (id<QLPreviewItem>)_preview;
}

@end

// ---- The app ----

@interface AppDelegate : UIResponder <UIApplicationDelegate>
@property(nonatomic, strong) UIWindow *window;
@end

@implementation AppDelegate

- (BOOL)application:(UIApplication *)app didFinishLaunchingWithOptions:(NSDictionary *)options {
  phone = tansu_start(folder(NSApplicationSupportDirectory, @"Tansu").UTF8String,
                      folder(NSDocumentDirectory, @"Vault").UTF8String);
  self.window = [[UIWindow alloc] initWithFrame:UIScreen.mainScreen.bounds];
  if (phone) {
    self.window.rootViewController = [Screen new];
  } else {
    UIViewController *empty = [UIViewController new];
    empty.view.backgroundColor = paper(NO);
    UILabel *label = [[UILabel alloc] initWithFrame:CGRectInset(empty.view.bounds, 24, 0)];
    label.numberOfLines = 0;
    label.textColor = UIColor.blackColor;
    label.text = @"Tansu couldn't open its storage. Check that the phone has free space, then "
                 @"start the app again.";
    [empty.view addSubview:label];
    self.window.rootViewController = empty;
  }
  [self.window makeKeyAndVisible];
  return YES;
}

/// The page saves when it is hidden; ask for the moment that takes.
- (void)applicationDidEnterBackground:(UIApplication *)app {
  __block UIBackgroundTaskIdentifier task = UIBackgroundTaskInvalid;
  void (^end)(void) = ^{
    if (task == UIBackgroundTaskInvalid) return;
    [app endBackgroundTask:task];
    task = UIBackgroundTaskInvalid;
  };
  task = [app beginBackgroundTaskWithExpirationHandler:end];
  dispatch_after(dispatch_time(DISPATCH_TIME_NOW, 5 * NSEC_PER_SEC), dispatch_get_main_queue(), end);
}

@end

int main(int argc, char *argv[]) {
  @autoreleasepool {
    return UIApplicationMain(argc, argv, nil, NSStringFromClass(AppDelegate.class));
  }
}
