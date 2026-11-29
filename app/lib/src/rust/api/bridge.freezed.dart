// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'bridge.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$SendError {





@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is SendError);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
    return 'SendError()';
}


}

/// @nodoc
class $SendErrorCopyWith<$Res>  {
$SendErrorCopyWith(SendError _, $Res Function(SendError) __);
}


/// Adds pattern-matching-related methods to [SendError].
extension SendErrorPatterns on SendError {
/// A variant of `map` that fallback to returning `orElse`.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case _:
///     return orElse();
/// }
/// ```

@optionalTypeArgs TResult maybeMap<TResult extends Object?>({TResult Function( SendError_Canceled value)?  canceled,TResult Function( SendError_Other value)?  other,required TResult orElse(),}){
final _that = this;
switch (_that) {
case SendError_Canceled() when canceled != null:
return canceled(_that);case SendError_Other() when other != null:
return other(_that);case _:
  return orElse();

}
}
/// A `switch`-like method, using callbacks.
///
/// Callbacks receives the raw object, upcasted.
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case final Subclass2 value:
///     return ...;
/// }
/// ```

@optionalTypeArgs TResult map<TResult extends Object?>({required TResult Function( SendError_Canceled value)  canceled,required TResult Function( SendError_Other value)  other,}){
final _that = this;
switch (_that) {
case SendError_Canceled():
return canceled(_that);case SendError_Other():
return other(_that);}
}
/// A variant of `map` that fallback to returning `null`.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case _:
///     return null;
/// }
/// ```

@optionalTypeArgs TResult? mapOrNull<TResult extends Object?>({TResult? Function( SendError_Canceled value)?  canceled,TResult? Function( SendError_Other value)?  other,}){
final _that = this;
switch (_that) {
case SendError_Canceled() when canceled != null:
return canceled(_that);case SendError_Other() when other != null:
return other(_that);case _:
  return null;

}
}
/// A variant of `when` that fallback to an `orElse` callback.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case _:
///     return orElse();
/// }
/// ```

@optionalTypeArgs TResult maybeWhen<TResult extends Object?>({TResult Function()?  canceled,TResult Function( String field0)?  other,required TResult orElse(),}) {final _that = this;
switch (_that) {
case SendError_Canceled() when canceled != null:
return canceled();case SendError_Other() when other != null:
return other(_that.field0);case _:
  return orElse();

}
}
/// A `switch`-like method, using callbacks.
///
/// As opposed to `map`, this offers destructuring.
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case Subclass2(:final field2):
///     return ...;
/// }
/// ```

@optionalTypeArgs TResult when<TResult extends Object?>({required TResult Function()  canceled,required TResult Function( String field0)  other,}) {final _that = this;
switch (_that) {
case SendError_Canceled():
return canceled();case SendError_Other():
return other(_that.field0);}
}
/// A variant of `when` that fallback to returning `null`
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case _:
///     return null;
/// }
/// ```

@optionalTypeArgs TResult? whenOrNull<TResult extends Object?>({TResult? Function()?  canceled,TResult? Function( String field0)?  other,}) {final _that = this;
switch (_that) {
case SendError_Canceled() when canceled != null:
return canceled();case SendError_Other() when other != null:
return other(_that.field0);case _:
  return null;

}
}

}

/// @nodoc


class SendError_Canceled extends SendError {
  const SendError_Canceled(): super._();
  






@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is SendError_Canceled);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
    return 'SendError.canceled()';
}


}




/// @nodoc


class SendError_Other extends SendError {
  const SendError_Other(this.field0): super._();
  

 final  String field0;

/// Create a copy of SendError
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$SendError_OtherCopyWith<SendError_Other> get copyWith => _$SendError_OtherCopyWithImpl<SendError_Other>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is SendError_Other&&(identical(other.field0, field0) || other.field0 == field0));
}


@override
int get hashCode {
    return Object.hash(runtimeType,field0);
}

@override
String toString() {
    return 'SendError.other(field0: $field0)';
}


}

/// @nodoc
abstract mixin class $SendError_OtherCopyWith<$Res> implements $SendErrorCopyWith<$Res> {
  factory $SendError_OtherCopyWith(SendError_Other value, $Res Function(SendError_Other) _then) = _$SendError_OtherCopyWithImpl;
@useResult
$Res call({
 String field0
});




}
/// @nodoc
class _$SendError_OtherCopyWithImpl<$Res>
    implements $SendError_OtherCopyWith<$Res> {
  _$SendError_OtherCopyWithImpl(this._self, this._then);

  final SendError_Other _self;
  final $Res Function(SendError_Other) _then;

/// Create a copy of SendError
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? field0 = null,}) {
  return _then(SendError_Other(
null == field0 ? _self.field0 : field0 // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

// dart format on
