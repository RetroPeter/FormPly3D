// FormPly3D for iPad: hands over to the app (Rust, apps/formply3d-ios), which runs UIKit
// itself and does not return. Around it: the on-screen keyboard's height (so the app can keep a
// text field above it), the system's light or dark look, and the system's file picker (Files
// app: iCloud Drive, On My iPad, …).
#import <UIKit/UIKit.h>
#import <UniformTypeIdentifiers/UniformTypeIdentifiers.h>
#import <PhotosUI/PhotosUI.h>

extern void formply_main(void);
extern void formply_keyboard(double height);
extern void formply_dark(bool dark);
extern void formply_picked(const char *path);
extern void formply_exported(const char *name);
extern void formply_photo_saved(bool saved);

/// Hands the picked file (a copy the app may keep) to the app, or nothing when cancelled.
@interface FormPlyPicker : NSObject <UIDocumentPickerDelegate>
@end

@implementation FormPlyPicker
- (void)documentPicker:(UIDocumentPickerViewController *)controller didPickDocumentsAtURLs:(NSArray<NSURL *> *)urls {
    (void)controller;
    NSURL *url = urls.firstObject;
    formply_picked(url ? url.fileSystemRepresentation : NULL);
}
- (void)documentPickerWasCancelled:(UIDocumentPickerViewController *)controller {
    (void)controller;
    formply_picked(NULL);
}
@end

/// Tells the app where an exported file was placed (its name), or that it was not.
@interface FormPlyExporter : NSObject <UIDocumentPickerDelegate>
@end

@implementation FormPlyExporter
- (void)documentPicker:(UIDocumentPickerViewController *)controller didPickDocumentsAtURLs:(NSArray<NSURL *> *)urls {
    (void)controller;
    NSURL *url = urls.firstObject;
    formply_exported(url ? url.lastPathComponent.UTF8String : NULL);
}
- (void)documentPickerWasCancelled:(UIDocumentPickerViewController *)controller {
    (void)controller;
    formply_exported(NULL);
}
@end

/// Hands a photo to the app as a JPEG in the scratch folder (the app reads no HEIC).
@interface FormPlyPhotos : NSObject <PHPickerViewControllerDelegate>
@end

@implementation FormPlyPhotos
- (void)picker:(PHPickerViewController *)picker didFinishPicking:(NSArray<PHPickerResult *> *)results {
    [picker dismissViewControllerAnimated:YES completion:nil];
    NSItemProvider *item = results.firstObject.itemProvider;
    if (![item canLoadObjectOfClass:UIImage.class]) {
        formply_picked(NULL);
        return;
    }
    [item loadObjectOfClass:UIImage.class completionHandler:^(id<NSItemProviderReading> object, NSError *error) {
        (void)error;
        NSData *jpeg = [object isKindOfClass:UIImage.class] ? UIImageJPEGRepresentation((UIImage *)object, 0.9) : nil;
        NSString *path = [NSTemporaryDirectory() stringByAppendingPathComponent:@"Foto.jpg"];
        formply_picked(jpeg && [jpeg writeToFile:path atomically:YES] ? path.fileSystemRepresentation : NULL);
    }];
}
@end

/// Tells the app whether a picture went into Photos.
@interface FormPlyPhotoSaver : NSObject
@end

@implementation FormPlyPhotoSaver
- (void)image:(UIImage *)image didFinishSavingWithError:(NSError *)error contextInfo:(void *)info {
    (void)image;
    (void)info;
    formply_photo_saved(error == nil);
}
@end

static FormPlyPicker *picker_delegate;
static FormPlyPhotoSaver *photo_saver;
static FormPlyPhotos *photos_delegate;
static FormPlyExporter *exporter_delegate;

/// The view controller on top, to show a picker over.
static UIViewController *top_controller(void) {
    UIViewController *top = nil;
    for (UIScene *scene in UIApplication.sharedApplication.connectedScenes) {
        if (![scene isKindOfClass:UIWindowScene.class]) continue;
        for (UIWindow *window in ((UIWindowScene *)scene).windows) {
            if (window.isKeyWindow) top = window.rootViewController;
        }
    }
    // without scenes (the window comes from the app itself): the application's windows
    if (!top) {
        for (UIWindow *window in UIApplication.sharedApplication.windows) {
            if (window.rootViewController) top = window.rootViewController;
        }
    }
    while (top.presentedViewController) top = top.presentedViewController;
    return top;
}

/// Called by the app (on the main thread): lets the user place a copy of the file at `path`.
void formply_export_file(const char *path) {
    UIViewController *top = top_controller();
    NSURL *url = [NSURL fileURLWithPath:[NSString stringWithUTF8String:path]];
    if (!top || !url) {
        formply_exported(NULL);
        return;
    }
    if (!exporter_delegate) exporter_delegate = [FormPlyExporter new];
    UIDocumentPickerViewController *picker = [[UIDocumentPickerViewController alloc] initForExportingURLs:@[url] asCopy:YES];
    picker.delegate = exporter_delegate;
    [top presentViewController:picker animated:YES completion:nil];
}

/// Called by the app (on the main thread): puts the picture at `path` into Photos (the system
/// asks once whether FormPly3D may add photos).
void formply_save_photo(const char *path) {
    UIImage *image = [UIImage imageWithContentsOfFile:[NSString stringWithUTF8String:path]];
    if (!image) {
        formply_photo_saved(false);
        return;
    }
    if (!photo_saver) photo_saver = [FormPlyPhotoSaver new];
    UIImageWriteToSavedPhotosAlbum(image, photo_saver, @selector(image:didFinishSavingWithError:contextInfo:), NULL);
}

/// The Files picker for one file of `types`.
static void pick_from_files(NSArray<UTType *> *types) {
    UIViewController *top = top_controller();
    if (!top) {
        formply_picked(NULL);
        return;
    }
    if (!picker_delegate) picker_delegate = [FormPlyPicker new];
    UIDocumentPickerViewController *picker = [[UIDocumentPickerViewController alloc] initForOpeningContentTypes:types asCopy:YES];
    picker.delegate = picker_delegate;
    picker.allowsMultipleSelection = NO;
    [top presentViewController:picker animated:YES completion:nil];
}

/// Called by the app (on the main thread): shows the Files picker for one file. Every kind of
/// file can be chosen; the app says when it cannot open one.
void formply_pick_file(void) {
    pick_from_files(@[UTTypeItem]);
}

/// Called by the app (on the main thread): a picture from Photos or from Files, as asked.
void formply_pick_picture(void) {
    UIViewController *top = top_controller();
    if (!top) {
        formply_picked(NULL);
        return;
    }
    BOOL de = [NSLocale.preferredLanguages.firstObject hasPrefix:@"de"];
    UIAlertController *ask = [UIAlertController alertControllerWithTitle:nil message:nil preferredStyle:UIAlertControllerStyleActionSheet];
    [ask addAction:[UIAlertAction actionWithTitle:(de ? @"Aus Fotos" : @"From Photos") style:UIAlertActionStyleDefault handler:^(UIAlertAction *a) {
        (void)a;
        PHPickerConfiguration *config = [PHPickerConfiguration new];
        config.filter = PHPickerFilter.imagesFilter;
        config.selectionLimit = 1;
        PHPickerViewController *picker = [[PHPickerViewController alloc] initWithConfiguration:config];
        if (!photos_delegate) photos_delegate = [FormPlyPhotos new];
        picker.delegate = photos_delegate;
        [top_controller() presentViewController:picker animated:YES completion:nil];
    }]];
    [ask addAction:[UIAlertAction actionWithTitle:(de ? @"Aus Dateien" : @"From Files") style:UIAlertActionStyleDefault handler:^(UIAlertAction *a) {
        (void)a;
        pick_from_files(@[UTTypePNG, UTTypeJPEG]);
    }]];
    [ask addAction:[UIAlertAction actionWithTitle:(de ? @"Abbrechen" : @"Cancel") style:UIAlertActionStyleCancel handler:^(UIAlertAction *a) {
        (void)a;
        formply_picked(NULL);
    }]];
    // on the iPad an action sheet needs a place to point at: the middle of the screen
    ask.popoverPresentationController.sourceView = top.view;
    ask.popoverPresentationController.sourceRect = CGRectMake(CGRectGetMidX(top.view.bounds), CGRectGetMidY(top.view.bounds), 1, 1);
    ask.popoverPresentationController.permittedArrowDirections = 0;
    [top presentViewController:ask animated:YES completion:nil];
}

int main(int argc, char *argv[]) {
    (void)argc;
    (void)argv;
    @autoreleasepool {
        NSNotificationCenter *center = [NSNotificationCenter defaultCenter];
        [center addObserverForName:UIKeyboardWillChangeFrameNotification object:nil queue:nil usingBlock:^(NSNotification *note) {
            CGRect end = [note.userInfo[UIKeyboardFrameEndUserInfoKey] CGRectValue];
            CGRect screen = UIScreen.mainScreen.bounds;
            // how much of the screen's bottom it covers (a floating keyboard: none)
            double covered = CGRectGetMaxY(end) >= CGRectGetMaxY(screen) - 1.0 ? CGRectGetMaxY(screen) - CGRectGetMinY(end) : 0.0;
            formply_keyboard(covered > 0.0 ? covered : 0.0);
        }];
        [center addObserverForName:UIKeyboardWillHideNotification object:nil queue:nil usingBlock:^(NSNotification *note) {
            (void)note;
            formply_keyboard(0.0);
        }];
        // the system's light or dark look, for the app's setting "System": at the start and each
        // time the app comes back to the front (changing it in Settings or the Control Centre
        // leaves the app for a moment)
        [center addObserverForName:UIApplicationDidBecomeActiveNotification object:nil queue:nil usingBlock:^(NSNotification *note) {
            (void)note;
            formply_dark(UIScreen.mainScreen.traitCollection.userInterfaceStyle == UIUserInterfaceStyleDark);
        }];
    }
    formply_main();
    return 0;
}
